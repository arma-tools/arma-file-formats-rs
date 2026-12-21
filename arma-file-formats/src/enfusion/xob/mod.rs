//! Enfusion models (`.xob`).
//!
//! An IFF style `FORM` of type `XOB9`: [`XobHead`] with the materials, bones and the headers of the
//! LODs, the LZ4 compressed meshes, the [colliders](XobCollider) and an [`XobOccupancyGrid`].
//!
//! ```no_run
//! use std::{fs::File, io::BufReader};
//!
//! use arma_file_formats::enfusion::xob::Xob;
//!
//! let xob = Xob::from(&mut BufReader::new(File::open("model.xob")?))?;
//! for material in &xob.head.materials {
//!     println!("{}: {}", material.name, material.path);
//! }
//! // Most detailed first
//! for lod in &xob.head.lods {
//!     let triangles: u32 = lod.sections.iter().map(|section| section.triangle_count).sum();
//!     println!("{triangles} triangles in {} sections", lod.sections.len());
//! }
//! # Ok::<(), arma_file_formats::errors::AffError>(())
//! ```

mod collider;
mod head;
mod mesh;
mod volume;
#[allow(clippy::module_inception)]
mod xob;

pub use self::{collider::*, head::*, mesh::*, volume::*, xob::*};
