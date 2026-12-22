//! Real Virtuality worlds (`.wrp`), read only.
//!
//! - [`OPRW`]: binarized worlds, what the game loads. Version 10 and later.
//! - [`WVR8`]: editable worlds (`8WVR`), what Terrain Builder exports.
//!
//! ```no_run
//! use std::{fs::File, io::BufReader};
//!
//! use arma_file_formats::real_virtuality::wrp::OPRW;
//!
//! let world = OPRW::from_read(&mut BufReader::new(File::open("world.wrp")?))?;
//! println!("{} objects of {} models", world.objects.len(), world.models.len());
//! # Ok::<(), arma_file_formats::errors::AffError>(())
//! ```

mod oprw;
mod quadtree;
mod wvr8;

pub use self::quadtree::*;

pub use self::{
    oprw::{OPRW, *},
    wvr8::{WVR8, *},
};
