//! Keys and signatures of PBOs (`.biprivatekey`, `.bikey`, `.bisign`).
//!
//! ```no_run
//! use arma_file_formats::real_virtuality::{
//!     pbo::Pbo,
//!     sign::{PrivateKey, PublicKey, SignVersion},
//! };
//!
//! let mut private_key = PrivateKey::generate("my_key");
//! private_key.write_file("my_key.biprivatekey")?;
//! let mut public_key = PublicKey::from(private_key.clone());
//! public_key.write_file("my_key.bikey")?;
//!
//! let pbo = Pbo::from_path("addon.pbo")?;
//! let mut signature = pbo.sign(SignVersion::V3, &private_key)?;
//! signature.write_file("addon.pbo.my_key.bisign")?;
//!
//! pbo.verify(&public_key, &signature)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod private_key;
mod public_key;
mod signature;

pub(crate) use self::private_key::KEY_LENGTH;
pub use self::{
    private_key::PrivateKey,
    public_key::PublicKey,
    signature::{SignVersion, Signature},
};
/// The integers of keys and signatures.
pub use num_bigint::BigUint;
