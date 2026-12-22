# arma-file-formats

[![crates.io](https://img.shields.io/crates/v/arma-file-formats)](https://crates.io/crates/arma-file-formats)
[![docs.rs](https://img.shields.io/docsrs/arma-file-formats)](https://docs.rs/arma-file-formats)
[![codecov](https://codecov.io/gh/arma-tools/arma-file-formats-rs/graph/badge.svg)](https://codecov.io/gh/arma-tools/arma-file-formats-rs)

Reads and writes the files of Arma 3 (Real Virtuality) and Arma Reforger (Enfusion), in pure Rust.

- [`arma-file-formats`](https://docs.rs/arma-file-formats): the library.
- [`aff`](https://github.com/arma-tools/arma-file-formats-rs/blob/main/arma-file-formats-cli/README.md): a command line tool to look into game files and unpack archives, also as an MCP server for AI assistants.

## Command line tool

Download `aff` for Windows or Linux from the [releases](https://github.com/arma-tools/arma-file-formats-rs/releases), or build it with a current stable Rust (also on macOS):

```sh
cargo install arma-file-formats-cli
```

```sh
aff info model.p3d                      # what is this file?
aff ls addon.pbo "*.paa"                # list files in a PBO or PAK
aff cat addon.pbo config.bin            # print a binarized config as text
aff extract data.pak out "Prefabs/*"    # unpack
```

All commands and the MCP server are described in the [README of `aff`](https://github.com/arma-tools/arma-file-formats-rs/blob/main/arma-file-formats-cli/README.md).

## Library

```sh
cargo add arma-file-formats
```

```rust
use std::{fs::File, io::BufReader};

use arma_file_formats::real_virtuality::{pbo::PboReader, rap::Cfg};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut pbo = PboReader::from_stream(BufReader::new(File::open("addon.pbo")?))?;
    if let Some(entry) = pbo.get_entry("config.bin")? {
        let config = Cfg::read_data(&entry.data)?;
        println!("{config}");
    }
    Ok(())
}
```

The [documentation](https://docs.rs/arma-file-formats) describes every format, with examples.

| Feature | Default | |
| --- | --- | --- |
| `real_virtuality` | yes | The formats of Arma 3 |
| `enfusion` | yes | The formats of Arma Reforger |
| `parallel` | no | Encode and decode PAA textures on several threads |

## Formats

### Real Virtuality

| Files | Read | Write |
| --- | --- | --- |
| `.pbo` archives | ✓ | |
| `.bikey`, `.biprivatekey`, `.bisign` keys and signatures | ✓ | ✓ |
| Configs: `config.bin`, `.cpp`, `.rvmat`, `.sqm`, ... | ✓ | as text |
| `.paa`, `.pac` textures | ✓ | DXT1, DXT5 |
| `.p3d` models, binarized (ODOL) | ✓ | |
| `.p3d` models, editable (MLOD) | ✓ | ✓ |
| `.rtm` animations | ✓ | ✓ |
| `.wrp` worlds (OPRW, 8WVR) | ✓ | |
| `.wss` sounds | ✓ | ✓ |
| `.lip` lip sync | ✓ | ✓ |
| `.fxy` fonts | ✓ | ✓ |
| `.sqfc` compiled scripts | ✓ | ✓ |
| `stringtable.bin` | ✓ | ✓ |
| `texHeaders.bin` | ✓ | ✓ |

### Enfusion

| Files | Read | Write |
| --- | --- | --- |
| `.pak` archives | ✓ | ✓ |
| `resourceDatabase.rdb` | ✓ | ✓ |
| Text resources: `.et`, `.conf`, `.layout`, ... | ✓ | |
| `.emat` materials | ✓ | |
| `.edds` textures | ✓ | |
| `.xob` models | ✓ | |
| `.anm` animations | ✓ | ✓ |
| `.ent` worlds | ✓ | ✓ |
| `.terr`, `.ttile` terrains | ✓ | ✓ |
| `.topo` 2D maps | ✓ | ✓ |
| `.smap` sound maps | ✓ | ✓ |
| `.smd` shore maps | ✓ | ✓ |
| `.nmn`, `.ntile` navmeshes | ✓ | ✓ |
| `.snd` sounds | ✓ | ✓ |
| `.fnt` fonts | ✓ | ✓ |
| `.stars` star catalogs | ✓ | ✓ |

## Development

```sh
cargo nextest run     # tests
cargo test --doc      # examples in the documentation
```

Many tests need files of the games. They are in encrypted archives, which [nextest](https://nexte.st) unpacks before the first run, with the password in the environment variable `AFF_TEST_DATA_PW` or in `.env`. For `cargo test`, unpack them with `cargo run -p aff-test-data-setup`.

### Release

1. Set the new version in [`Cargo.toml`](https://github.com/arma-tools/arma-file-formats-rs/blob/main/Cargo.toml), in `workspace.package` and `workspace.dependencies`, and run `cargo check` to update `Cargo.lock`.
2. Update [`CHANGELOG.md`](https://github.com/arma-tools/arma-file-formats-rs/blob/main/CHANGELOG.md) with [git-cliff](https://git-cliff.org) (`cargo install git-cliff`), then merge all three to `main`:

   ```sh
   git cliff --tag 0.2.0 -o CHANGELOG.md
   ```

3. Tag it and push the tag:

   ```sh
   git tag 0.2.0
   git push origin 0.2.0
   ```

The [release workflow](https://github.com/arma-tools/arma-file-formats-rs/blob/main/.github/workflows/release.yml) builds `aff`, creates the GitHub release with the changes since the previous release as its notes ([`cliff.toml`](https://github.com/arma-tools/arma-file-formats-rs/blob/main/cliff.toml)) and publishes both crates to crates.io. It publishes with [Trusted Publishing](https://crates.io/docs/trusted-publishing), without a stored token: both crates trust the workflow `release.yml` of this repository in their settings on crates.io.

Started by hand, the workflow only builds, without releasing anything.

## License

[MIT](https://github.com/arma-tools/arma-file-formats-rs/blob/main/LICENSE)

This project is not affiliated with Bohemia Interactive.
