//! Binarized stringtables (`stringtable.bin`, `BLMX`).
//!
//! Binarize of the Arma 3 Tools and HEMTT turn a PBO's `stringtable.xml` into `stringtable.bin`,
//! the same translations without the XML. Packages and containers are gone.
//!
//! Little endian, strings are NUL terminated UTF-8, lists are a `u32` count and the items:
//!
//! - `BLMX`, the list of language names.
//! - The list of `u32` offsets from the start of the file, one per language, to the block of its
//!   translations.
//! - The list of key IDs.
//! - The [blocks](Stringtable::blocks), each a list of strings, one per key.
//!
//! Binarize keeps the order of the XML for keys and languages and writes one block per language,
//! also for languages with the same strings. It writes the file only if every key has every
//! language of the XML, an empty element counts as missing. HEMTT always writes 25 or 27
//! languages, English first, and the ones without any translation point at the English block.
//! The writer puts the blocks right after the keys, in order, like both of them do.
//!
//! All 209 `stringtable.bin` of the mods checked (built by HEMTT) and Binarize's output for XML
//! probes read and write byte exact.
//!
//! ```no_run
//! use std::{fs::File, io::BufReader};
//!
//! use arma_file_formats::real_virtuality::stringtable::Stringtable;
//!
//! let table = Stringtable::from(&mut BufReader::new(File::open("stringtable.bin")?))?;
//! if let Some(text) = table.get("STR_my_key", "English") {
//!     println!("{text}");
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#[allow(clippy::module_inception)]
mod stringtable;

pub use self::stringtable::*;
