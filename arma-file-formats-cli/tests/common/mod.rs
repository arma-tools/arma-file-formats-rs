#![allow(dead_code)]

use std::{
    fs,
    path::{Path, PathBuf},
};

pub const PROBE_PAK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../arma-file-formats/tests/enfusion/pak_probes/probe.pak"
);

/// An empty folder for the test `name`.
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes a PBO with the prefix `x\test` and these files, all stored.
pub fn write_pbo(path: &Path, files: &[(&str, &[u8])]) {
    let mut pbo = b"\0sreV".to_vec();
    pbo.extend([0; 16]);
    pbo.extend(b"prefix\0x\\test\0\0");
    for (name, data) in files {
        pbo.extend(name.as_bytes());
        pbo.extend([0; 1 + 4 + 4 + 4]);
        pbo.extend(1_700_000_000_u32.to_le_bytes());
        pbo.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    }
    pbo.extend([0; 21]);
    for (_, data) in files {
        pbo.extend(*data);
    }
    pbo.extend([0; 21]);
    fs::write(path, pbo).unwrap();
}

/// A rapified `class A { x = 1; };`
pub fn rapified_config() -> Vec<u8> {
    let mut cfg = b"\0raP".to_vec();
    cfg.extend(0_u32.to_le_bytes());
    cfg.extend(8_u32.to_le_bytes());
    // Offset of the enums, then the root class: no parent, one entry
    cfg.extend(0_u32.to_le_bytes());
    cfg.extend([0, 1]);
    // A class and the offset of its body
    cfg.extend(b"\0A\0");
    let body = u32::try_from(cfg.len() + 4).unwrap();
    cfg.extend(body.to_le_bytes());
    // The body: no parent, one entry, an integer
    cfg.extend([0, 1]);
    cfg.extend(b"\x01\x02x\0");
    cfg.extend(1_u32.to_le_bytes());
    cfg
}
