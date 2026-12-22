use std::{
    fs::{self, File},
    io::{BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

use indexmap::IndexMap;
use num_bigint::BigUint;
use sha1::{Digest, Sha1, digest::Output};

use crate::{
    core::read::ReadExtTrait,
    errors::AffError,
    real_virtuality::sign::{KEY_LENGTH, PrivateKey, PublicKey, SignVersion, Signature},
};

use super::entry::Entry;

const PBO_MAGIC: &str = "sreV";

const V2_EXCLUDE_LIST: [&str; 13] = [
    "paa", "jpg", "p3d", "tga", "rvmat", "lip", "ogg", "wss", "png", "rtm", "pac", "fxy", "wrp",
];

const V3_INCLUDE_LIST: [&str; 11] = [
    "sqf", "inc", "bikb", "ext", "fsm", "sqm", "hpp", "cfg", "sqs", "h", "sqfc",
];

#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub struct Pbo {
    pub properties: IndexMap<String, String>,

    pub entries: IndexMap<String, Entry>,
    pub hash: Vec<u8>,
}

impl Pbo {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Self, AffError> {
        let file = File::open(path)?;
        let mut buf_reader = BufReader::new(file);
        Self::from_stream(&mut buf_reader)
    }

    pub fn from_stream<R>(reader: &mut R) -> Result<Self, AffError>
    where
        R: Read + Seek,
    {
        let mut pbo = Self::new();
        pbo.read(reader, false)?;
        Ok(pbo)
    }

    #[must_use]
    pub fn get_prefix(&self) -> String {
        self.properties
            .get("prefix")
            .map_or_else(String::new, |prefix| {
                let mut prefix = prefix.to_string();
                prefix.push('\\');
                prefix.to_lowercase()
            })
    }

    fn handle_prefix(&self, entry_path: &str) -> String {
        let entry_path = entry_path.to_lowercase();
        let prefix = self.get_prefix();
        if entry_path.starts_with(&prefix) {
            entry_path.replacen(&prefix, "", 1)
        } else {
            entry_path
        }
    }

    #[must_use]
    pub fn has_entry(&self, entry_path: &str) -> bool {
        self.entries.contains_key(&self.handle_prefix(entry_path))
    }

    pub(crate) fn read<R>(&mut self, reader: &mut R, skip_data: bool) -> Result<(), AffError>
    where
        R: Read + Seek,
    {
        if reader.read_u8()? != 0
            || reader.read_string(4)? != PBO_MAGIC
            || reader.read_bytes(16)?.into_iter().all(|x| x != 0)
        {
            return Err(AffError::InvalidFileError);
        }

        while reader.peek_u8()? != 0 {
            self.properties
                .insert(reader.read_string_zt()?, reader.read_string_zt()?);
        }
        reader.read_u8()?;

        // Apparently, a pbo can have multiple entries with the same filename, which is just hilarious.
        let mut entries = Vec::new();
        while reader.peek_u8()? != 0 {
            let mut entry = Entry::new();
            entry.read(reader)?;

            entries.push(entry);
        }

        reader.read_bytes(21)?;
        let mut data_pos = reader.stream_position()?;

        for entry in &mut entries {
            entry.data_offset = data_pos;
            data_pos += u64::from(entry.data_size);
        }

        self.entries = entries
            .into_iter()
            .map(|x| (x.filename.clone(), x))
            .collect();

        if !skip_data {
            for entry in &mut self.entries {
                entry.1.read_data(reader)?;
            }
        }

        reader.seek(SeekFrom::Start(data_pos))?;
        if reader.read_u8()? != 0 {
            return Err(AffError::InvalidFileError);
        }

        self.hash = reader.read_bytes(20)?;

        Ok(())
    }

    pub(crate) fn get_entry<R>(
        &mut self,
        entry_path: &str,
        reader: &mut R,
    ) -> Result<Option<Entry>, AffError>
    where
        R: Read + Seek,
    {
        let entry_path = &self.handle_prefix(entry_path);

        if let Some(entry) = self.entries.get_mut(entry_path) {
            if entry.data.is_empty() {
                entry.read_data(reader)?;
            }
            Ok(Some(entry.clone()))
        } else {
            Ok(None)
        }
    }

    pub fn extract_single_file<R>(
        &mut self,
        entry_path: &str,
        out_path: &str,
        full_path: bool,
        reader: &mut R,
    ) -> Result<(), AffError>
    where
        R: Read + Seek,
    {
        let entry_path = &self.handle_prefix(entry_path);

        if let Some(entry) = self.get_entry(entry_path, reader)? {
            // Entry paths use `\`, split them so every platform gets directories. Empty, `.`
            // and `..` parts are dropped, the file stays under `out_path`.
            let parts: Vec<&str> = entry
                .filename
                .split(['\\', '/'])
                .filter(|part| !matches!(*part, "" | "." | ".."))
                .collect();
            let mut out_path = PathBuf::from(out_path);
            if full_path {
                out_path.extend(&parts);
            } else if let Some(filename) = parts.last() {
                out_path.push(filename);
            }

            if let Some(dir) = out_path.parent() {
                fs::create_dir_all(dir)?;
            }

            fs::write(out_path, entry.data)?;

            Ok(())
        } else {
            Err(AffError::PboEntryNotFound(entry_path.clone()))
        }
    }

    pub(crate) fn generate_hashes(
        &self,
        version: SignVersion,
        length: u32,
    ) -> (BigUint, BigUint, BigUint) {
        let checksum = &self.hash;

        let hash1 = checksum.as_slice();

        let mut hash2 = Sha1::new();
        hash2.update(hash1);
        hash2.update(self.namehash());

        if let Some(prefix) = self.properties.get("prefix") {
            hash2.update(prefix.as_bytes());
            if !prefix.ends_with('\\') {
                hash2.update(b"\\");
            }
        }

        let mut hash3 = Sha1::new();
        hash3.update(self.filehash(version));
        hash3.update(self.namehash());
        if let Some(prefix) = self.properties.get("prefix") {
            hash3.update(prefix.as_bytes());
            if !prefix.ends_with('\\') {
                hash3.update(b"\\");
            }
        }
        (
            Self::pad_hash(hash1, (length / 8) as usize),
            Self::pad_hash(&hash2.finalize(), (length / 8) as usize),
            Self::pad_hash(&hash3.finalize(), (length / 8) as usize),
        )
    }

    /// Signs the PBO with `priv_key`. Fails if the key is not a valid RSA key.
    pub fn sign(&self, version: SignVersion, priv_key: &PrivateKey) -> Result<Signature, AffError> {
        let (hash1, hash2, hash3) = self.generate_hashes(version, KEY_LENGTH);

        let mut sig = Signature::new();
        sig.version = version;
        sig.authority = priv_key.authority.clone();
        sig.exponent = priv_key.exponent;
        sig.n_length = (priv_key.n.to_bytes_le().len() * 8) as u32;
        sig.n = priv_key.n.clone();

        sig.sig1 = priv_key.private_op(&hash1)?;
        sig.sig1_length = sig.sig1.to_bytes_le().len() as u32;

        sig.sig2 = priv_key.private_op(&hash2)?;
        sig.sig2_length = sig.sig2.to_bytes_le().len() as u32;

        sig.sig3 = priv_key.private_op(&hash3)?;
        sig.sig3_length = sig.sig3.to_bytes_le().len() as u32;

        Ok(sig)
    }

    /// Checks that `signature` was made for this PBO with the private key of `public_key`.
    pub fn verify(&self, public_key: &PublicKey, signature: &Signature) -> anyhow::Result<()> {
        anyhow::ensure!(
            public_key.authority == signature.authority,
            "the signature is from authority {}, the key from {}",
            signature.authority,
            public_key.authority
        );
        // The signature carries a copy of the key, it has to be this key.
        anyhow::ensure!(
            public_key.n == signature.n && public_key.exponent == signature.exponent,
            "the signature was made with another key of authority {}",
            signature.authority
        );

        let (pbo_hash1, pbo_hash2, pbo_hash3) =
            self.generate_hashes(signature.version, signature.n_length);
        let (sign_hash1, sign_hash2, sign_hash3) = signature.get_hashes();

        anyhow::ensure!(sign_hash1 == pbo_hash1, "the PBO checksum differs (hash 1)");
        anyhow::ensure!(sign_hash2 == pbo_hash2, "the file names differ (hash 2)");
        anyhow::ensure!(sign_hash3 == pbo_hash3, "the file contents differ (hash 3)");
        Ok(())
    }

    pub(crate) fn pad_hash(hash: &[u8], size: usize) -> BigUint {
        let mut data: Vec<u8> = vec![0, 1];
        data.resize(size - 36, 255);
        data.extend(b"\x00\x30\x21\x30\x09\x06\x05\x2b");
        data.extend(b"\x0e\x03\x02\x1a\x05\x00\x04\x14");
        data.extend(hash);
        BigUint::from_bytes_be(&data)
    }

    pub(crate) fn namehash(&self) -> Output<Sha1> {
        let mut hash = Sha1::new();

        for entry in self.sorted_entries() {
            if entry.1.data.is_empty() {
                continue;
            }

            hash.update(entry.0.replace('/', "\\").to_lowercase().as_bytes());
        }

        hash.finalize()
    }

    pub(crate) fn filehash(&self, version: SignVersion) -> Output<Sha1> {
        let mut hash = Sha1::new();

        let mut empty = true;

        for entry in self.sorted_entries() {
            let file_ext = entry.0.split('.').last().unwrap();

            // V2 hashes every file but textures, models, sounds and the like, V3 only scripts
            // and configs.
            let hashed = match version {
                SignVersion::V2 => !V2_EXCLUDE_LIST.contains(&file_ext),
                SignVersion::V3 => V3_INCLUDE_LIST.contains(&file_ext),
            };
            if !hashed {
                continue;
            }

            hash.update(&entry.1.data);
            empty = false;
        }

        if empty {
            match version {
                SignVersion::V2 => hash.update(b"nothing"),
                SignVersion::V3 => hash.update(b"gnihton"),
            }
        }

        hash.finalize()
    }
}

impl Pbo {
    /// The entries sorted by their lower case path, the order signatures hash them in.
    fn sorted_entries(&self) -> impl Iterator<Item = (&String, &Entry)> {
        let mut entries: Vec<_> = self.entries.iter().collect();
        entries.sort_by_cached_key(|(path, _)| path.to_lowercase());
        entries.into_iter()
    }
}
