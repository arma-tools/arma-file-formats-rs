mod common;

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use common::{PROBE_PAK, rapified_config, temp_dir, write_pbo};
use serde_json::Value;

fn aff(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aff"))
        .args(args)
        .output()
        .unwrap()
}

/// Output of a command that has to succeed.
fn ok(args: &[&str]) -> String {
    let output = aff(args);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{args:?}: {error}");
    String::from_utf8(output.stdout).unwrap()
}

/// Message of a command that has to fail.
fn err(args: &[&str]) -> String {
    let output = aff(args);
    assert!(!output.status.success(), "{args:?}");
    String::from_utf8(output.stderr).unwrap()
}

fn str(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn info() {
    let dir = temp_dir("cli_info");
    let pbo = dir.join("a.pbo");
    write_pbo(
        &pbo,
        &[("config.bin", &rapified_config()), ("a.sqf", b"x = 1;\n")],
    );
    let info: Value = serde_json::from_str(&ok(&["info", "--json", str(&pbo)])).unwrap();
    assert_eq!(info["format"], "PBO archive");
    assert_eq!(info["files"], 2);
    assert_eq!(info["properties"]["prefix"], "x\\test");
    assert_eq!(info["extensions"]["sqf"], 1);

    assert_eq!(
        ok(&["info", str(&pbo), "config.bin"]),
        format!(
            "format: rapified config\nsize: {}\nclasses: A\n",
            rapified_config().len()
        )
    );
    assert!(ok(&["info", PROBE_PAK]).starts_with("format: PAK archive\n"));

    let text = dir.join("a.emat");
    fs::write(&text, "MatPBRBasic {\n}\n").unwrap();
    assert!(ok(&["info", str(&text)]).starts_with("format: Enfusion text resource\n"));
    fs::write(&text, "word\n").unwrap();
    assert!(ok(&["info", str(&text)]).starts_with("format: text\n"));

    // Goes by the contents, not the name
    let unknown = dir.join("unknown.p3d");
    fs::write(&unknown, b"RTM_0101").unwrap();
    assert!(err(&["info", str(&unknown)]).contains("RTM Error"));
    fs::write(&unknown, b"\x01\x00").unwrap();
    assert!(err(&["info", str(&unknown)]).contains("unknown.p3d: "));
    let unknown = dir.join("unknown");
    fs::write(&unknown, b"\x01\x00").unwrap();
    assert!(err(&["info", str(&unknown)]).contains("unknown format, starts with 01 00"));
}

#[test]
fn ls() {
    let dir = temp_dir("cli_ls");
    let pbo = dir.join("a.pbo");
    write_pbo(&pbo, &[("ui\\a.paa", b"123"), ("ui\\b\x1b[31m.txt", b"")]);
    assert_eq!(
        ok(&["ls", str(&pbo)]),
        "         3  ui\\a.paa\n         0  ui\\b\\u{1b}[31m.txt\n"
    );
    assert_eq!(
        ok(&["ls", str(&pbo), "UI/*.paa"]),
        "         3  ui\\a.paa\n"
    );
    assert_eq!(ok(&["ls", str(&pbo), "nothing"]), "");

    let entries: Value = serde_json::from_str(&ok(&["ls", "--json", str(&pbo)])).unwrap();
    assert_eq!(entries[0]["path"], "ui\\a.paa");
    assert_eq!(entries[0]["stored_size"], 3);
    assert!(
        entries[0]["timestamp"]
            .as_str()
            .unwrap()
            .starts_with("2023-11-14")
    );

    assert_eq!(ok(&["ls", PROBE_PAK]).lines().count(), 9);
    assert!(err(&["ls", file!()]).contains("cli.rs"));
}

#[test]
fn cat() {
    let dir = temp_dir("cli_cat");
    let pbo = dir.join("a.pbo");
    write_pbo(
        &pbo,
        &[
            ("sub\\config.bin", &rapified_config()),
            ("a.sqf", b"x = 1;\n"),
            ("a.paa", b"\x01\xff\0\0"),
        ],
    );
    let pbo = str(&pbo);
    let source = "class A\n{\n    x = 1;\n};\n";
    for path in [
        "sub\\config.bin",
        "Sub/Config.BIN",
        "/x/test/sub/config.bin",
    ] {
        assert_eq!(ok(&["cat", pbo, path]), source);
    }
    assert_eq!(ok(&["cat", pbo, "a.sqf"]), "x = 1;\n");
    assert!(err(&["cat", pbo, "a.paa"]).contains("not a text file"));
    assert!(err(&["cat", pbo, "b.sqf"]).contains("no file `b.sqf`"));
    let raw = aff(&["cat", "--raw", pbo, "a.paa"]);
    assert_eq!(raw.stdout, b"\x01\xff\0\0");

    let config = dir.join("config.bin");
    fs::write(&config, rapified_config()).unwrap();
    assert_eq!(ok(&["cat", str(&config)]), source);

    assert!(ok(&["cat", PROBE_PAK, "scripts/game/pp_hello.c"]).contains("Hello"));
}

#[test]
fn extract() {
    let dir = temp_dir("cli_extract");
    let pbo = dir.join("a.pbo");
    write_pbo(&pbo, &[("a\\b.txt", b"1"), ("c.sqf", b"22")]);
    let out = dir.join("out");
    let (pbo, out_arg) = (str(&pbo), str(&out));

    assert!(ok(&["extract", pbo, out_arg, "*.txt"]).starts_with("1 files, 1 bytes"));
    assert_eq!(fs::read(out.join("a/b.txt")).unwrap(), b"1");
    assert!(!out.join("c.sqf").exists());

    // Nothing is written when one of the files exists
    fs::write(out.join("a/b.txt"), "mine").unwrap();
    assert!(err(&["extract", pbo, out_arg]).contains("1 of 2 files exist already"));
    assert!(!out.join("c.sqf").exists());
    assert_eq!(fs::read(out.join("a/b.txt")).unwrap(), b"mine");
    ok(&["extract", "--force", pbo, out_arg]);
    assert_eq!(fs::read(out.join("a/b.txt")).unwrap(), b"1");
    assert_eq!(fs::read(out.join("c.sqf")).unwrap(), b"22");

    assert!(err(&["extract", pbo, out_arg, "nothing"]).contains("no files match"));

    let out = dir.join("pak");
    assert!(ok(&["extract", PROBE_PAK, str(&out)]).starts_with("9 files, 158010 bytes"));
    let big = fs::read(out.join("Scripts/Game/Deep/Nested/Dir/PP_Big.c")).unwrap();
    assert_eq!(big.len(), 157_893);
}

#[test]
fn extract_hostile_paths() {
    let dir = temp_dir("cli_extract_hostile");
    let pbo = dir.join("a.pbo");
    write_pbo(
        &pbo,
        &[
            ("..\\..\\up.txt", b"1"),
            ("c:\\drive.txt", b"2"),
            ("/root.txt", b"3"),
            ("nul", b"4"),
            ("same/file.txt", b"5"),
            ("same\\file.txt", b"6"),
            ("..", b"7"),
        ],
    );
    let out = dir.join("in/out");
    let output = aff(&["extract", str(&pbo), str(&out)]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("5 files, 5 bytes"));
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(errors.lines().count(), 2, "{errors}");
    assert!(errors.contains("same\\file.txt: would be written to the same file"));
    assert!(errors.contains("..: the path has no file name"));

    for (path, data) in [
        ("up.txt", "1"),
        ("c_/drive.txt", "2"),
        ("root.txt", "3"),
        ("_nul", "4"),
        ("same/file.txt", "5"),
    ] {
        assert_eq!(fs::read_to_string(out.join(path)).unwrap(), data, "{path}");
    }
    // Next to the PBO there is only the folder it was extracted to
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    assert_eq!(fs::read_dir(dir.join("in")).unwrap().count(), 1);
}
