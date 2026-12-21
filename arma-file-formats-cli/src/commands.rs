//! What the commands do, without how the result is shown.

use std::{
    any::Any,
    fs::{self, File},
    io::{BufReader, Cursor},
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};

use anyhow::{Context, Result, anyhow};
use serde_json::{Map, Value};

use crate::{
    archive::{Archive, ArchiveEntry, Extracted, Pattern},
    info::describe,
    text::to_text,
};

/// Summary of `file`, or of the file at `path` inside of it.
pub fn info(file: &Path, path: Option<&str>) -> Result<Map<String, Value>> {
    run(file, path, || match path {
        Some(path) => describe(path, &mut Cursor::new(Archive::open(file)?.read(path)?)),
        None => describe(
            &file.to_string_lossy(),
            &mut BufReader::new(File::open(file)?),
        ),
    })
}

/// The files in an archive that match `pattern`.
pub fn ls(archive: &Path, pattern: Option<&str>) -> Result<Vec<ArchiveEntry>> {
    run(archive, None, || {
        let pattern = pattern.map(Pattern::new);
        let mut entries = Archive::open(archive)?.entries();
        entries.retain(|entry| pattern.as_ref().is_none_or(|p| p.matches(&entry.path)));
        Ok(entries)
    })
}

/// The contents of `file`, or of the file at `path` inside of it.
pub fn read(file: &Path, path: Option<&str>) -> Result<Vec<u8>> {
    run(file, path, || match path {
        Some(path) => Archive::open(file)?.read(path),
        None => Ok(fs::read(file)?),
    })
}

/// Like [`read`], as text. Rapified configs are turned back into their source.
pub fn cat(file: &Path, path: Option<&str>) -> Result<String> {
    let data = read(file, path)?;
    run(file, path, || Ok(to_text(&data)?.into_owned()))
}

/// Writes files of an archive to the folder `out`, see [`Archive::extract`].
pub fn extract(
    archive: &Path,
    out: &Path,
    pattern: Option<&str>,
    overwrite: bool,
) -> Result<Extracted> {
    run(archive, None, || {
        Archive::open(archive)?.extract(out, pattern.map(Pattern::new).as_ref(), overwrite)
    })
}

/// The error with its causes in one line. Many errors of the library contain the text of their
/// cause, it is not repeated.
pub fn message(error: &anyhow::Error) -> String {
    let mut message = String::new();
    for cause in error.chain().map(ToString::to_string) {
        let cause = cause.trim();
        if message.contains(cause) {
            continue;
        }
        if !message.is_empty() {
            message.push_str(": ");
        }
        message.push_str(cause);
    }
    message
}

/// Names the file in errors. Some readers panic on damaged files, that's an error like any other
/// here.
fn run<T>(file: &Path, path: Option<&str>, command: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(command))
        .unwrap_or_else(|panic| Err(anyhow!("the reader panicked: {}", panic_message(&*panic))))
        .with_context(|| match path {
            Some(path) => format!("{} in {}", path, file.display()),
            None => file.display().to_string(),
        })
}

fn panic_message(panic: &(dyn Any + Send)) -> &str {
    panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panics_are_errors() {
        let panic = |panic: fn()| {
            let error = run(Path::new("a.wrp"), None, || {
                panic();
                Ok(())
            })
            .unwrap_err();
            message(&error)
        };
        let error = run::<()>(Path::new("a.pbo"), Some("b.wrp"), || panic!("static")).unwrap_err();
        assert_eq!(
            message(&error),
            "b.wrp in a.pbo: the reader panicked: static"
        );
        // Not known at compile time, the message is a `String` then
        assert_eq!(
            panic(|| panic!("number {}", std::hint::black_box(1))),
            "a.wrp: the reader panicked: number 1"
        );
        assert_eq!(
            panic(|| std::panic::panic_any(1)),
            "a.wrp: the reader panicked: no message"
        );
    }
}
