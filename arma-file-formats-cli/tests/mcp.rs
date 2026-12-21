mod common;

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

use common::{PROBE_PAK, rapified_config, temp_dir, write_pbo};
use serde_json::{Value, json};

struct Client {
    server: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    id: u64,
}

impl Client {
    fn start() -> Self {
        let mut server = Command::new(env!("CARGO_BIN_EXE_aff"))
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut client = Self {
            stdin: server.stdin.take(),
            stdout: BufReader::new(server.stdout.take().unwrap()),
            server,
            id: 0,
        };
        let info = client.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "test", "version": "1"},
            }),
        );
        assert_eq!(info["result"]["serverInfo"]["name"], "aff");
        assert!(info["result"]["capabilities"]["tools"].is_object());
        client.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        client
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin.as_mut().unwrap(), "{message}").unwrap();
    }

    /// The next line of the server has to be the response, anything else it prints fails.
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let id = self.id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).expect(&line);
        assert_eq!(response["id"], id, "{line}");
        response
    }

    /// Text of the result and whether it is an error.
    fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let response = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        let result = &response["result"];
        let text = result["content"][0]["text"].as_str().expect(tool);
        (text.to_owned(), result["isError"] == true)
    }

    fn ok(&mut self, tool: &str, arguments: Value) -> String {
        let (text, is_error) = self.call(tool, arguments);
        assert!(!is_error, "{text}");
        text
    }

    fn err(&mut self, tool: &str, arguments: Value) -> String {
        let (text, is_error) = self.call(tool, arguments);
        assert!(is_error, "{text}");
        text
    }

    /// The server ends by itself when its stdin is closed.
    fn stop(mut self) {
        self.stdin = None;
        assert!(self.server.wait().unwrap().success());
    }
}

/// Marks the stored file `name` of a PBO as compressed, its data is none.
fn break_entry(pbo: &Path, name: &str) {
    let mut data = fs::read(pbo).unwrap();
    let name = format!("{name}\0");
    let start = data
        .windows(name.len())
        .position(|window| window == name.as_bytes())
        .unwrap()
        + name.len();
    data[start..start + 4].copy_from_slice(b"srpC");
    data[start + 4..start + 8].copy_from_slice(&100_u32.to_le_bytes());
    fs::write(pbo, data).unwrap();
}

#[test]
fn tools() {
    let mut client = Client::start();
    let tools = client.request("tools/list", json!({}));
    let tools = tools["result"]["tools"].as_array().unwrap().clone();
    let mut names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(names, ["cat", "extract", "info", "ls"]);
    for tool in &tools {
        let read_only = tool["name"] != "extract";
        assert_eq!(tool["annotations"]["readOnlyHint"], read_only, "{tool}");
        assert!(tool["description"].as_str().unwrap().len() > 40, "{tool}");
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
    }
    client.stop();
}

#[test]
fn calls() {
    let dir = temp_dir("mcp_calls");
    let pbo = dir.join("a.pbo");
    let script = "x = 1;\n".repeat(600);
    write_pbo(
        &pbo,
        &[
            ("config.bin", &rapified_config()),
            ("a.sqf", script.as_bytes()),
            ("empty.sqf", b""),
            ("broken.sqf", b"abc"),
            ("broken.wrp", b"OPRW"),
        ],
    );
    break_entry(&pbo, "broken.sqf");
    let mut client = Client::start();

    let info = client.ok("info", json!({"file": pbo}));
    assert!(info.starts_with("format: PBO archive\n"), "{info}");
    let info = client.ok("info", json!({"file": pbo, "path": "config.bin"}));
    assert!(info.contains("classes: A\n"), "{info}");

    assert_eq!(
        client.ok(
            "ls",
            json!({"archive": pbo, "pattern": "*.sqf", "limit": 1})
        ),
        "4200\ta.sqf\n[files 1 to 1 of 3, continue with offset 2]"
    );
    assert_eq!(
        client.ok("ls", json!({"archive": pbo, "pattern": "nothing"})),
        "[no files match]"
    );
    let files = client.ok("ls", json!({"archive": PROBE_PAK}));
    assert_eq!(files.lines().count(), 9);

    let config = client.ok("cat", json!({"file": pbo, "path": "CONFIG.bin"}));
    assert_eq!(config, "class A\n{\n    x = 1;\n};\n");
    let text = client.ok("cat", json!({"file": pbo, "path": "a.sqf"}));
    assert!(text.ends_with("[lines 1 to 500 of 600, continue with offset 501]"));
    let text = client.ok("cat", json!({"file": pbo, "path": "a.sqf", "offset": 501}));
    assert_eq!(text, "x = 1;\n".repeat(100));
    let text = client.ok("cat", json!({"file": pbo, "path": "empty.sqf"}));
    assert_eq!(text, "[empty file]");

    // The library reports these in debug builds, not on stdout
    client.ok("cat", json!({"file": pbo, "path": "broken.sqf"}));
    // Damaged files don't end the server
    client.err("info", json!({"file": pbo, "path": "broken.wrp"}));
    let error = client.err("info", json!({"file": dir.join("missing.pbo")}));
    assert!(error.contains("missing.pbo"), "{error}");

    let unknown = client.request(
        "tools/call",
        json!({"name": "ls", "arguments": {"archive": pbo, "filter": "x"}}),
    );
    assert!(unknown.to_string().contains("filter"), "{unknown}");
    client.stop();
}

#[test]
fn extract() {
    let dir = temp_dir("mcp_extract");
    let pbo = dir.join("a.pbo");
    write_pbo(&pbo, &[("a\\b.txt", b"1"), ("..", b"2")]);
    let out = dir.join("out");
    let mut client = Client::start();

    let error = client.err("extract", json!({"archive": pbo, "out_dir": "out"}));
    assert!(error.contains("absolute"), "{error}");

    let text = client.ok("extract", json!({"archive": pbo, "out_dir": out}));
    assert!(text.starts_with("1 files, 1 bytes"), "{text}");
    assert!(text.contains("\n1 files failed:\n..: "), "{text}");
    assert_eq!(fs::read(out.join("a/b.txt")).unwrap(), b"1");

    let arguments = json!({"archive": pbo, "out_dir": out, "pattern": "b.txt"});
    let error = client.err("extract", arguments.clone());
    assert!(error.contains("exist already"), "{error}");
    let mut arguments = arguments;
    arguments["overwrite"] = json!(true);
    client.ok("extract", arguments);

    // Nothing could be written, and only the first errors are listed
    let names: Vec<_> = (0..25).map(|i| format!("{}..", "..\\".repeat(i))).collect();
    let files: Vec<_> = names.iter().map(|name| (&**name, &b"1"[..])).collect();
    write_pbo(&pbo, &files);
    let error = client.err("extract", json!({"archive": pbo, "out_dir": out}));
    assert!(error.starts_with("0 files, 0 bytes"), "{error}");
    assert!(error.contains("\n25 files failed:\n"), "{error}");
    assert!(error.ends_with("\n..."), "{error}");
    assert_eq!(error.lines().count(), 23, "{error}");
    client.stop();
}
