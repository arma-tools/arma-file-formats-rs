# aff

A command line tool to look into the files of Arma 3 (Real Virtuality) and Arma Reforger (Enfusion). It reads [these formats](https://github.com/arma-tools/arma-file-formats-rs#formats) with the library [`arma-file-formats`](https://crates.io/crates/arma-file-formats).

## Install

Download it for Windows, Linux or macOS from the [releases](https://github.com/arma-tools/arma-file-formats-rs/releases) and unpack it, it is a single program without dependencies. Or build it with a current stable Rust:

```sh
cargo install arma-file-formats-cli
```

The macOS builds are not signed. If macOS refuses to start a downloaded `aff`, remove the quarantine flag with `xattr -d com.apple.quarantine aff`.

## Commands

| Command | |
| --- | --- |
| `aff info <file> [path]` | Recognize a file and summarize it |
| `aff ls <archive> [pattern]` | List the files in a PBO or PAK with their unpacked sizes |
| `aff cat <file> [path]` | Print a text file, rapified configs as their source |
| `aff extract <archive> <out> [pattern]` | Unpack files of a PBO or PAK, with their folders |
| `aff mcp` | Serve the other commands as tools for AI assistants |

- `[path]` is a file inside of the archive `<file>`, so `info` and `cat` work without unpacking.
- `[pattern]` is a part of the path (`config.bin`), or a pattern for the whole path with `*` and `?` (`"data/*.paa"`, `*` also matches slashes). It ignores case and the kind of slash.

### info

Goes by the first bytes of the file, then by its extension. `--json` prints the summary as JSON.

```console
$ aff info box2mat.xob
format: XOB model
size: 793
bounds_min: -1.0, -1.0, -1.0
bounds_max: 1.0, 1.0, 1.0
lods:
  - triangles: 12, vertices: 24, sections: 2
materials:
  MatA: {346C9B3FB59729F2}Assets/Probes/Data/MatA.emat
  MatB: {6A84B27C0A1AA7FD}Assets/Probes/Data/MatB.emat
bones: 0
colliders: 0
```

### ls

`--json` adds the stored size and the time of each file.

```console
$ aff ls probe.pak "Scripts/*"
    157893  Scripts/Game/Deep/Nested/Dir/PP_Big.c
        17  Scripts/Game/Deep/PP_Tiny.c
        50  Scripts/Game/PP_Hello.c
```

### cat

`--raw` prints the bytes as they are, also of binary files:

```sh
aff cat addon.pbo config.bin > config.cpp
aff cat --raw addon.pbo data/logo_ca.paa > logo_ca.paa
```

### extract

Existing files are only overwritten with `--force`. Files never end up outside of the output folder, whatever their paths in the archive are, and names that Windows can't store are changed.

```sh
aff extract addon.pbo out
aff extract addon.pbo out "*.sqf"
```

If some files can't be unpacked, the others are, and the exit code is not 0.

## MCP server

`aff mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server on stdin and stdout. It gives AI assistants the tools `info`, `ls`, `cat` and `extract`. In Claude Code:

```sh
claude mcp add aff -- aff mcp
```

Other clients usually have a JSON configuration:

```json
{
  "mcpServers": {
    "aff": {
      "command": "aff",
      "args": ["mcp"]
    }
  }
}
```

Use the full path of `aff` if it is not in your `PATH`.

The server is not restricted to a folder: it reads any file you can read, and `extract` writes to any folder you can write to.

## License

[MIT](https://github.com/arma-tools/arma-file-formats-rs/blob/main/LICENSE)
