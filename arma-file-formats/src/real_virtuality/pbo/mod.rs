//! Real Virtuality archives (`.pbo`), read only.
//!
//! [`Pbo`] reads the whole archive into memory. [`PboReader`] reads the list of files and gets their
//! contents when they are needed. The paths of the files are lower case and use `\`, compressed files
//! are unpacked.
//!
//! ```no_run
//! use std::{fs::File, io::BufReader};
//!
//! use arma_file_formats::real_virtuality::pbo::PboReader;
//!
//! let mut pbo = PboReader::from_stream(BufReader::new(File::open("addon.pbo")?))?;
//! for (path, entry) in &pbo.pbo.entries {
//!     println!("{path}: {} bytes", entry.size());
//! }
//! if let Some(entry) = pbo.get_entry("functions\\fn_init.sqf")? {
//!     println!("{}", String::from_utf8_lossy(&entry.data));
//! }
//! # Ok::<(), arma_file_formats::errors::AffError>(())
//! ```
//!
//! [`Pbo::sign`] and [`Pbo::verify`] make and check signatures, see [`sign`](super::sign).

mod archive;
mod archive_reader;
mod entry;

pub use self::{archive::Pbo, archive_reader::PboReader, entry::Entry};
