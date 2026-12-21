//! Real Virtuality models (`.p3d`).
//!
//! - [`ODOL`]: binarized models, what the game ships. Versions 28 to 75 can be read.
//! - [`Mlod`]: editable models, what Object Builder saves, see [`mlod`].
//!
//! [`OdolLazyReader`] reads the LODs of an ODOL only when they are needed:
//!
//! ```no_run
//! use std::{fs::File, io::BufReader};
//!
//! use arma_file_formats::real_virtuality::p3d::{OdolLazyReader, ResolutionEnum};
//!
//! let mut model = OdolLazyReader::from_reader(BufReader::new(File::open("model.p3d")?))?;
//! println!("version {}, {} LODs", model.odol.version, model.odol.resolutions.len());
//!
//! let geometry = model.read_lod(ResolutionEnum::Geometry)?;
//! println!("{} vertices", geometry.vertices.len());
//! # Ok::<(), arma_file_formats::errors::AffError>(())
//! ```

mod animations;
mod enums;
mod face_data;
mod lod;
pub mod mlod;
mod model_info;
mod odol;
mod skeleton;

pub use self::{
    animations::*, enums::*, face_data::*, lod::*, mlod::*, model_info::*, odol::*, skeleton::*,
};
