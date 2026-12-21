//! Real Virtuality textures (`.paa`, `.pac`).
//!
//! Reads DXT1, DXT5, RGBA4444, ARGB1555 and gray with alpha, see [`Paa::pixel_type`] for the layout
//! of the decoded pixels. Writes DXT1 and DXT5.
//!
//! ```no_run
//! use std::{fs::File, io::{BufReader, BufWriter}};
//!
//! use arma_file_formats::real_virtuality::paa::Paa;
//!
//! // Only the largest mipmap, `None` reads all of them
//! let paa = Paa::from_reader(&mut BufReader::new(File::open("texture_co.paa")?), Some(&[0]))?;
//! let mipmap = &paa.mipmaps[0];
//! println!("{}x{}: {} bytes", mipmap.width, mipmap.height, mipmap.data.len());
//!
//! // Makes the smaller mipmaps, and takes DXT1 or DXT5 depending on the alpha channel
//! let red = [255, 0, 0, 255].repeat(256 * 256);
//! let mut out = BufWriter::new(File::create("red_co.paa")?);
//! Paa::from_image(256, 256, red).write(&mut out, None)?;
//! # Ok::<(), arma_file_formats::errors::PaaError>(())
//! ```

mod mipmap;
#[allow(clippy::module_inception)]
mod paa;
mod tagg;

pub use self::{mipmap::Mipmap, paa::Paa, tagg::Tagg};
