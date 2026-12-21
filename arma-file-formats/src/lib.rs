//! Readers and writers for the file formats of Bohemia Interactive's games, in pure Rust.
//!
//! - [`real_virtuality`]: Arma 3 and older games of the Real Virtuality engine.
//! - [`enfusion`]: Arma Reforger, the Enfusion engine.
//!
//! Each format has a module, which describes the layout of the files and what is supported.
//!
//! # Real Virtuality
//!
//! | Files | Module | Read | Write |
//! | --- | --- | --- | --- |
//! | `.pbo` archives | [`pbo`](real_virtuality::pbo) | yes | no |
//! | `.bikey`, `.biprivatekey`, `.bisign` | [`sign`](real_virtuality::sign) | yes | yes, also sign and verify |
//! | Configs: `config.bin`, `.cpp`, `.rvmat`, `.sqm`, ... | [`rap`](real_virtuality::rap) | binary and text | text |
//! | `.paa`, `.pac` textures | [`paa`](real_virtuality::paa) | yes | DXT1, DXT5 |
//! | `.p3d` models, binarized (ODOL) | [`p3d`](real_virtuality::p3d) | yes | no |
//! | `.p3d` models, editable (MLOD) | [`p3d::mlod`](real_virtuality::p3d::mlod) | yes | yes |
//! | `.rtm` animations | [`rtm`](real_virtuality::rtm) | yes | yes |
//! | `.wrp` worlds (OPRW, 8WVR) | [`wrp`](real_virtuality::wrp) | yes | no |
//! | `.wss` sounds | [`wss`](real_virtuality::wss) | yes | yes |
//! | `.lip` lip sync | [`lip`](real_virtuality::lip) | yes | yes |
//! | `.fxy` fonts | [`fxy`](real_virtuality::fxy) | yes | yes |
//! | `.sqfc` compiled scripts | [`sqfc`](real_virtuality::sqfc) | yes | yes |
//! | `stringtable.bin` | [`stringtable`](real_virtuality::stringtable) | yes | yes |
//! | `texHeaders.bin` | [`texheaders`](real_virtuality::texheaders) | yes | yes |
//!
//! # Enfusion
//!
//! | Files | Module | Read | Write |
//! | --- | --- | --- | --- |
//! | `.pak` archives | [`pak`](enfusion::pak) | yes | yes |
//! | `resourceDatabase.rdb` | [`rdb`](enfusion::rdb) | yes | yes |
//! | Text resources: `.et`, `.conf`, `.layout`, ... | [`text`](enfusion::text) | yes | no |
//! | `.emat` materials | [`emat`](enfusion::emat) | yes | no |
//! | `.edds` textures | [`edds`](enfusion::edds) | yes | no |
//! | `.xob` models | [`xob`](enfusion::xob) | yes | no |
//! | `.anm` animations | [`anm`](enfusion::anm) | yes | yes |
//! | `.ent` worlds | [`ent`](enfusion::ent) | yes | yes |
//! | `.terr` terrains | [`terr`](enfusion::terr) | yes | yes |
//! | `.ttile` terrain tiles | [`ttile`](enfusion::ttile) | yes | yes |
//! | `.topo` 2D maps | [`topo`](enfusion::topo) | yes | yes |
//! | `.smap` sound maps | [`smap`](enfusion::smap) | yes | yes |
//! | `.smd` shore maps | [`smd`](enfusion::smd) | yes | yes |
//! | `.nmn`, `.ntile` navmeshes | [`navmesh`](enfusion::navmesh) | yes | yes |
//! | `.snd` sounds | [`snd`](enfusion::snd) | yes | yes |
//! | `.fnt` fonts | [`fnt`](enfusion::fnt) | yes | yes |
//! | `.stars` star catalogs | [`stars`](enfusion::stars) | yes | yes |
//!
//! # Example
//!
//! Reads the config of an addon without unpacking the PBO:
//!
//! ```no_run
//! use std::{fs::File, io::BufReader};
//!
//! use arma_file_formats::real_virtuality::{pbo::PboReader, rap::Cfg};
//!
//! let mut pbo = PboReader::from_stream(BufReader::new(File::open("addon.pbo")?))?;
//! if let Some(entry) = pbo.get_entry("config.bin")? {
//!     let config = Cfg::read_data(&entry.data)?;
//!     // The source of the config
//!     println!("{config}");
//! }
//! # Ok::<(), arma_file_formats::errors::AffError>(())
//! ```
//!
//! # Features
//!
//! - `real_virtuality` and `enfusion`, both on by default: the formats of that engine.
//! - `parallel`: encodes and decodes PAA textures on several threads with `rayon`.
//!
//! # Damaged files
//!
//! Errors are an [`AffError`](errors::AffError) or the error of the format it wraps. Some readers
//! still panic on damaged files, use [`std::panic::catch_unwind`] if you read files you don't trust.

#![warn(missing_docs)]
#![warn(clippy::cargo)]
#![warn(clippy::pedantic)]
#![warn(clippy::nursery)]
#![warn(clippy::unwrap_used)]
#![warn(clippy::expect_used)]
#![allow(missing_docs)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::missing_panics_doc)]
#![allow(clippy::no_effect_underscore_binding)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::cast_possible_truncation)]
#![allow(clippy::cast_sign_loss)]
#![allow(clippy::cast_possible_wrap)]
#![allow(clippy::cast_precision_loss)]
#![allow(clippy::float_cmp)]
#![allow(clippy::multiple_crate_versions)]

pub mod core;
pub mod errors;

#[cfg(feature = "real_virtuality")]
pub mod real_virtuality;

#[cfg(feature = "enfusion")]
pub mod enfusion;
