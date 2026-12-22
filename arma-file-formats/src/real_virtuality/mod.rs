//! Formats of the Real Virtuality engine, the engine of Arma 3 and the games before it.
//!
//! Addons are [`pbo`] archives. Paths in configs and models are relative to the prefix of the PBO.

pub mod fxy;
pub mod lip;
pub mod p3d;
pub mod paa;
pub mod pbo;
pub mod rap;
pub mod rtm;
pub mod sign;
pub mod sqfc;
pub mod stringtable;
pub mod texheaders;
pub mod wrp;
pub mod wss;

mod binrw_utils;
pub mod types;
