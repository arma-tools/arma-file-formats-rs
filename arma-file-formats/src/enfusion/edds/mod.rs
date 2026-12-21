//! Enfusion textures (`.edds`).
//!
//! An `.edds` is a DDS whose mipmaps are stored smallest first and can be LZ4 compressed, see
//! [`RawEdds::from`]. [`Edds`] decodes every mipmap to pixels, [`RawEdds`] keeps them in their
//! [`EddsFormat`], for example block compressed to upload them to a GPU.
//!
//! ```no_run
//! use std::{fs::File, io::BufReader};
//!
//! use arma_file_formats::enfusion::edds::RawEdds;
//!
//! let edds = RawEdds::from(&mut BufReader::new(File::open("texture.edds")?))?;
//! // The largest mipmap is the last one
//! let index = edds.mipmaps.len() - 1;
//! let pixels = edds.decode_mipmap(index)?;
//! let mipmap = &edds.mipmaps[index];
//! println!("{}x{}: {} bytes", mipmap.width, mipmap.height, pixels.len());
//! # Ok::<(), arma_file_formats::errors::AffError>(())
//! ```

mod dds_header;
mod dds_header_enums;
#[allow(clippy::module_inception)]
mod edds;
mod format;

pub use self::{dds_header::DdsHeader, dds_header_enums::*, edds::*, format::*};
