//! One interface for both archive formats, PBO and PAK.

use std::{
    collections::HashMap,
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use arma_file_formats::{
    enfusion::pak::{PakReader, PakTimestamp},
    real_virtuality::pbo::{Pbo, PboReader},
};

pub const PBO_MAGIC: &[u8] = b"\0sreV";

pub enum Archive {
    Pbo { file: BufReader<File>, pbo: Pbo },
    Pak(PakReader<BufReader<File>>),
}

pub struct ArchiveEntry {
    /// Path as it is stored, PBOs separate with `\`, PAKs with `/`.
    pub path: String,
    pub size: u32,
    pub stored_size: u32,
    pub timestamp: Option<PakTimestamp>,
}

#[derive(Debug, Default)]
pub struct Extracted {
    pub files: Vec<PathBuf>,
    pub bytes: u64,
    /// Path in the archive and what went wrong.
    pub failed: Vec<(String, String)>,
}

impl Archive {
    /// Opens the archive and reads its list of files, no contents.
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = BufReader::new(File::open(path)?);
        let head = crate::info::read_head(&mut file)?;
        if head.starts_with(PBO_MAGIC) {
            let pbo = PboReader::from_stream(&mut file)?.pbo;
            Ok(Self::Pbo { file, pbo })
        } else if is_pak(&head) {
            Ok(Self::Pak(PakReader::from_stream(file)?))
        } else {
            bail!("not a PBO or PAK archive")
        }
    }

    pub fn entries(&self) -> Vec<ArchiveEntry> {
        match self {
            Self::Pbo { pbo, .. } => pbo
                .entries
                .iter()
                .map(|(path, entry)| ArchiveEntry {
                    path: path.clone(),
                    size: entry.size(),
                    stored_size: entry.stored_size(),
                    timestamp: (entry.timestamp != 0)
                        .then(|| PakTimestamp::from_unix_secs(entry.timestamp.into()))
                        .flatten(),
                })
                .collect(),
            Self::Pak(reader) => reader
                .pak
                .entries
                .iter()
                .map(|entry| ArchiveEntry {
                    path: entry.path.clone(),
                    size: entry.size,
                    stored_size: entry.compressed_size,
                    timestamp: Some(entry.timestamp),
                })
                .collect(),
        }
    }

    /// Reads the file at `path`, ignoring case. Accepts `/` and `\`, and for PBOs paths that
    /// start with the prefix.
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>> {
        let entries = self.entries();
        let find = |wanted: &str| entries.iter().position(|e| normalize(&e.path) == wanted);

        let wanted = normalize(path);
        let wanted = wanted.trim_start_matches('/');
        let mut index = find(wanted);
        if index.is_none()
            && let Self::Pbo { pbo, .. } = self
            && let Some(rest) = wanted.strip_prefix(&normalize(&pbo.get_prefix()))
        {
            index = find(rest);
        }
        let index = index.with_context(|| format!("no file `{path}` in the archive"))?;
        self.read_index(index)
    }

    fn read_index(&mut self, index: usize) -> Result<Vec<u8>> {
        match self {
            Self::Pbo { file, pbo } => {
                let (_, entry) = pbo.entries.get_index(index).context("no such entry")?;
                let mut entry = entry.clone();
                entry.read_data(file)?;
                Ok(entry.data)
            }
            Self::Pak(reader) => {
                let entry = reader.pak.entries.get(index).context("no such entry")?;
                Ok(reader.read_entry(entry)?)
            }
        }
    }

    /// Writes the files that match `pattern` to the folder `out`, with their folders. Paths in
    /// archives are not trusted, see [`output_path`]. A file that can't be extracted does not
    /// stop the others, but nothing is written when files exist and `overwrite` is not set.
    pub fn extract(
        &mut self,
        out: &Path,
        pattern: Option<&Pattern>,
        overwrite: bool,
    ) -> Result<Extracted> {
        let mut result = Extracted::default();
        let mut targets: Vec<(usize, String, PathBuf)> = Vec::new();
        // Case insensitive file systems would silently keep only one of them.
        let mut seen: HashMap<String, String> = HashMap::new();
        for (index, entry) in self.entries().into_iter().enumerate() {
            if pattern.is_some_and(|p| !p.matches(&entry.path)) {
                continue;
            }
            let Some(relative) = output_path(&entry.path) else {
                result
                    .failed
                    .push((entry.path, "the path has no file name".to_owned()));
                continue;
            };
            let key = relative.to_string_lossy().to_lowercase();
            if let Some(other) = seen.insert(key, entry.path.clone()) {
                let error = format!("would be written to the same file as `{other}`");
                result.failed.push((entry.path, error));
                continue;
            }
            targets.push((index, entry.path, out.join(relative)));
        }
        ensure!(
            !targets.is_empty() || !result.failed.is_empty(),
            "no files match"
        );

        if !overwrite {
            let existing: Vec<_> = targets.iter().filter(|(.., path)| path.exists()).collect();
            if let Some((.., first)) = existing.first() {
                bail!(
                    "{} of {} files exist already, the first is {}. Nothing was written, \
                     overwriting has to be requested",
                    existing.len(),
                    targets.len(),
                    first.display()
                );
            }
        }

        for (index, name, path) in targets {
            match self.extract_to(index, &path) {
                Ok(size) => {
                    result.bytes += size;
                    result.files.push(path);
                }
                Err(error) => result.failed.push((name, crate::commands::message(&error))),
            }
        }
        Ok(result)
    }

    fn extract_to(&mut self, index: usize, path: &Path) -> Result<u64> {
        let data = self.read_index(index)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(path, &data)?;
        Ok(data.len() as u64)
    }
}

pub fn is_pak(head: &[u8]) -> bool {
    head.starts_with(b"FORM") && head.get(8..12) == Some(b"PAC1")
}

/// Lowercase with `/`, to compare paths.
fn normalize(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

/// Filter for paths in an archive: matches anywhere in the path, or with `*` and `?` the whole
/// path. Ignores case and the kind of slash, `*` matches slashes too.
pub struct Pattern(String);

impl Pattern {
    pub fn new(pattern: &str) -> Self {
        Self(normalize(pattern))
    }

    pub fn matches(&self, path: &str) -> bool {
        let path = normalize(path);
        if !self.0.contains(['*', '?']) {
            return path.contains(&self.0);
        }

        let pattern: Vec<char> = self.0.chars().collect();
        let path: Vec<char> = path.chars().collect();
        let (mut p, mut i) = (0, 0);
        // The last `*` and where its match ends, to let it match one more on a mismatch.
        let mut star = None;
        while i < path.len() {
            if pattern.get(p) == Some(&'*') {
                star = Some((p, i));
                p += 1;
            } else if pattern.get(p).is_some_and(|c| *c == '?' || *c == path[i]) {
                p += 1;
                i += 1;
            } else if let Some((star_p, star_i)) = star {
                star = Some((star_p, star_i + 1));
                p = star_p + 1;
                i = star_i + 1;
            } else {
                return false;
            }
        }
        pattern[p..].iter().all(|c| *c == '*')
    }
}

/// Where to write a file of an archive, relative to the output folder. `..` and the like are
/// dropped, names that Windows does not allow or treats specially (devices, streams, dots and
/// spaces at the end) are changed. `None` if nothing is left.
fn output_path(path: &str) -> Option<PathBuf> {
    let parts: Vec<String> = path
        .split(['\\', '/'])
        .filter(|part| !matches!(*part, "" | "." | ".."))
        .map(safe_name)
        .collect();
    (!parts.is_empty()).then(|| parts.iter().collect())
}

fn safe_name(name: &str) -> String {
    let mut safe: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let kept = safe.trim_end_matches(['.', ' ']).len();
    let cut = safe.len() - kept;
    safe.truncate(kept);
    safe.extend(std::iter::repeat_n('_', cut));

    let stem = safe.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|device| {
        stem.strip_prefix(device).is_some_and(|rest| {
            let mut rest = rest.chars();
            matches!(rest.next(), Some('0'..='9' | '¹' | '²' | '³')) && rest.next().is_none()
        })
    });
    if numbered || matches!(&*stem, "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") {
        safe.insert(0, '_');
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        let matches = |pattern: &str, path: &str| Pattern::new(pattern).matches(path);
        assert!(matches("CONFIG", "addons\\main\\config.bin"));
        assert!(matches("main/config", "addons\\main\\config.bin"));
        assert!(matches("*.paa", "data\\ui\\icon.PAA"));
        assert!(matches("data/*_co.paa", "data\\a\\b_co.paa"));
        assert!(matches("*a*b?", "xaayabc"));
        assert!(matches("*", ""));
        assert!(!matches("*.paa", "icon.paa.txt"));
        assert!(!matches("config.?", "config.bin"));
        assert!(!matches("data/*", "x/data/a"));
    }

    #[test]
    fn output_paths_stay_inside() {
        let path = |path: &str| output_path(path).map(|p| p.to_string_lossy().replace('\\', "/"));
        assert_eq!(path("a\\b/c.txt").as_deref(), Some("a/b/c.txt"));
        assert_eq!(path("..\\..\\evil.txt").as_deref(), Some("evil.txt"));
        assert_eq!(path("/etc/passwd").as_deref(), Some("etc/passwd"));
        assert_eq!(path("C:\\evil.txt").as_deref(), Some("C_/evil.txt"));
        assert_eq!(path(".. \\a.\\b").as_deref(), Some("___/a_/b"));
        assert_eq!(path("file:stream\n").as_deref(), Some("file_stream_"));
        assert_eq!(path("nul").as_deref(), Some("_nul"));
        assert_eq!(path("Con.txt").as_deref(), Some("_Con.txt"));
        assert_eq!(path("com1.sqf").as_deref(), Some("_com1.sqf"));
        assert_eq!(path("common.sqf").as_deref(), Some("common.sqf"));
        assert_eq!(path("..\\."), None);
    }
}
