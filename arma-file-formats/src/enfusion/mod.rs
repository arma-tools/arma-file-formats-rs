//! Formats of the Enfusion engine, the engine of Arma Reforger.
//!
//! Game files are in [`pak`] archives and reference each other with a [`resource::ResourceRef`]. The
//! [`rdb`] next to the archives has the path of every resource.

pub mod anm;
pub mod edds;
pub mod emat;
pub mod ent;
pub mod fnt;
pub mod navmesh;
pub mod pak;
pub mod rdb;
pub mod resource;
pub mod smap;
pub mod smd;
pub mod snd;
pub mod stars;
pub mod terr;
pub mod text;
pub mod topo;
pub mod ttile;
pub mod xob;
