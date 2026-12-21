//! The commands as tools of an MCP server on stdin and stdout.
//!
//! Stdout belongs to the protocol, nothing else may print to it. Results go into the context of
//! a model, so long ones are cut into pages.

use std::path::{Path, PathBuf};

use anyhow::Result;
use rmcp::{
    ServerHandler, ServiceExt, handler::server::wrapper::Parameters, schemars, tool, tool_handler,
    tool_router, transport::stdio,
};
use serde::Deserialize;

use crate::{
    commands::{self, message},
    text::{clean, summary},
};

/// Most bytes of text in a result, about 10,000 tokens.
const MAX_TEXT: usize = 40_000;
const DEFAULT_FILES: usize = 200;
const DEFAULT_LINES: usize = 500;
/// Most errors `extract` lists.
const MAX_ERRORS: usize = 20;

/// Serves until the client closes stdin.
pub fn serve() -> Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            Server.serve(stdio()).await?.waiting().await?;
            Ok(())
        })
}

#[derive(Clone, Copy)]
struct Server;

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct InfoParams {
    /// Absolute path of the file.
    file: PathBuf,
    /// Look at this file inside of the PBO or PAK archive `file`.
    path: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct LsParams {
    /// Absolute path of the PBO or PAK.
    archive: PathBuf,
    /// Part of the path ("config.bin"), or the whole path with * and ? ("data/*.paa", * also
    /// matches slashes). Ignores case and the kind of slash.
    pattern: Option<String>,
    /// First file to list, from 1.
    offset: Option<usize>,
    /// Most files to list, 200 if not given.
    limit: Option<usize>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct CatParams {
    /// Absolute path of the file.
    file: PathBuf,
    /// Read this file inside of the PBO or PAK archive `file`.
    path: Option<String>,
    /// First line to return, from 1.
    offset: Option<usize>,
    /// Most lines to return, 500 if not given.
    limit: Option<usize>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct ExtractParams {
    /// Absolute path of the PBO or PAK.
    archive: PathBuf,
    /// Absolute path of the folder to write to, created if it does not exist.
    out_dir: PathBuf,
    /// Part of the path ("config.bin"), or the whole path with * and ? ("data/*.paa", * also
    /// matches slashes). Ignores case and the kind of slash. All files if not given.
    pattern: Option<String>,
    /// Overwrite files that exist. Otherwise nothing is written if one does.
    #[serde(default)]
    overwrite: bool,
}

#[tool_router]
impl Server {
    /// Recognize a file of an Arma or Enfusion (Arma Reforger, DayZ) game and summarize it:
    /// archives, models with their textures and materials, textures, configs, worlds, terrains,
    /// animations, sounds, fonts, signatures and more.
    #[tool(annotations(
        title = "Summarize a game file",
        read_only_hint = true,
        open_world_hint = false
    ))]
    async fn info(
        &self,
        Parameters(InfoParams { file, path }): Parameters<InfoParams>,
    ) -> Result<String, String> {
        run(move || {
            let info = commands::info(&file, path.as_deref()).map_err(|e| message(&e))?;
            Ok(cut(summary(&info)))
        })
        .await
    }

    /// List the files in a PBO or PAK archive, with their unpacked sizes in bytes.
    #[tool(annotations(
        title = "List an archive",
        read_only_hint = true,
        open_world_hint = false
    ))]
    async fn ls(
        &self,
        Parameters(LsParams {
            archive,
            pattern,
            offset,
            limit,
        }): Parameters<LsParams>,
    ) -> Result<String, String> {
        run(move || {
            let entries = commands::ls(&archive, pattern.as_deref()).map_err(|e| message(&e))?;
            if entries.is_empty() {
                return Ok("[no files match]".to_owned());
            }
            let lines: Vec<_> = entries
                .iter()
                .map(|entry| format!("{}\t{}", entry.size, clean(&entry.path)))
                .collect();
            let lines: Vec<_> = lines.iter().map(String::as_str).collect();
            page(&lines, "files", offset, limit.unwrap_or(DEFAULT_FILES))
        })
        .await
    }

    /// Read a text file, also from inside of a PBO or PAK archive. Binary (rapified) configs like
    /// config.bin are returned as their source.
    #[tool(annotations(
        title = "Read a text file",
        read_only_hint = true,
        open_world_hint = false
    ))]
    async fn cat(
        &self,
        Parameters(CatParams {
            file,
            path,
            offset,
            limit,
        }): Parameters<CatParams>,
    ) -> Result<String, String> {
        run(move || {
            let text = commands::cat(&file, path.as_deref()).map_err(|e| message(&e))?;
            if text.is_empty() {
                return Ok("[empty file]".to_owned());
            }
            let lines: Vec<_> = text.lines().collect();
            page(&lines, "lines", offset, limit.unwrap_or(DEFAULT_LINES))
        })
        .await
    }

    /// Unpack files of a PBO or PAK archive into a folder, with their folders. The files are
    /// written as they are in the archive, binary configs stay binary.
    #[tool(annotations(
        title = "Unpack an archive",
        read_only_hint = false,
        destructive_hint = true,
        idempotent_hint = true,
        open_world_hint = false
    ))]
    async fn extract(
        &self,
        Parameters(ExtractParams {
            archive,
            out_dir,
            pattern,
            overwrite,
        }): Parameters<ExtractParams>,
    ) -> Result<String, String> {
        run(move || extract(&archive, &out_dir, pattern.as_deref(), overwrite)).await
    }
}

#[tool_handler(
    name = "aff",
    instructions = "Reads files of Arma 3 and older (PBO, P3D, PAA, config.bin, ...) and of \
                    Enfusion games (PAK, XOB, EDDS, ...). Files inside of archives can be read \
                    in place: pass the archive and the path ls lists, there is no need to \
                    extract them."
)]
impl ServerHandler for Server {}

fn extract(
    archive: &Path,
    out_dir: &Path,
    pattern: Option<&str>,
    overwrite: bool,
) -> Result<String, String> {
    // Relative to wherever the client started the server
    if !out_dir.is_absolute() {
        return Err("out_dir has to be an absolute path".to_owned());
    }
    let result =
        commands::extract(archive, out_dir, pattern, overwrite).map_err(|e| message(&e))?;
    let mut text = format!(
        "{} files, {} bytes written to {}",
        result.files.len(),
        result.bytes,
        out_dir.display()
    );
    if result.failed.is_empty() {
        return Ok(text);
    }
    text.push_str(&format!("\n{} files failed:", result.failed.len()));
    for (path, error) in result.failed.iter().take(MAX_ERRORS) {
        text.push_str(&format!("\n{}: {error}", clean(path)));
    }
    if result.failed.len() > MAX_ERRORS {
        text.push_str("\n...");
    }
    if result.files.is_empty() {
        Err(text)
    } else {
        Ok(text)
    }
}

/// Reading large files takes a while, the server stays responsive.
async fn run(
    tool: impl FnOnce() -> Result<String, String> + Send + 'static,
) -> Result<String, String> {
    tokio::task::spawn_blocking(tool)
        .await
        .unwrap_or_else(|error| Err(error.to_string()))
}

/// At most `limit` of the lines from `offset` on, and how to get the rest.
fn page(lines: &[&str], unit: &str, offset: Option<usize>, limit: usize) -> Result<String, String> {
    let total = lines.len();
    let start = offset.unwrap_or(1).max(1) - 1;
    if start >= total {
        return Err(format!("offset is past the end, there are {total} {unit}"));
    }
    let mut text = String::new();
    let mut end = start;
    for line in lines[start..].iter().take(limit.max(1)) {
        if end > start && text.len() + line.len() > MAX_TEXT {
            break;
        }
        text.push_str(&cut((*line).to_owned()));
        text.push('\n');
        end += 1;
    }
    if end < total {
        text.push_str(&format!(
            "[{unit} {} to {end} of {total}, continue with offset {}]",
            start + 1,
            end + 1
        ));
    }
    Ok(text)
}

fn cut(mut text: String) -> String {
    if text.len() > MAX_TEXT {
        let total = text.len();
        text.truncate(text.floor_char_boundary(MAX_TEXT));
        text.push_str(&format!(" [cut, {MAX_TEXT} of {total} bytes]"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages() {
        let lines = ["a", "b", "c"];
        let page = |offset, limit| super::page(&lines, "lines", offset, limit);
        assert_eq!(page(None, 5).unwrap(), "a\nb\nc\n");
        assert_eq!(
            page(None, 2).unwrap(),
            "a\nb\n[lines 1 to 2 of 3, continue with offset 3]"
        );
        assert_eq!(page(Some(3), 2).unwrap(), "c\n");
        assert_eq!(page(Some(0), 3).unwrap(), "a\nb\nc\n");
        assert!(page(Some(4), 1).unwrap_err().contains("3 lines"));
    }

    #[test]
    fn panics_are_errors() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let error = runtime.block_on(run(|| panic!("broken"))).unwrap_err();
        assert!(error.contains("panicked"), "{error}");
    }

    #[test]
    fn long_lines_are_cut() {
        let long = "ä".repeat(MAX_TEXT);
        let text = page(&["a", &long, "b"], "lines", None, 10).unwrap();
        assert_eq!(text, "a\n[lines 1 to 1 of 3, continue with offset 2]");
        let text = page(&["a", &long, "b"], "lines", Some(2), 10).unwrap();
        assert!(text.len() < MAX_TEXT + 200);
        assert!(text.contains(" [cut, 40000 of 80000 bytes]\n"));
        assert!(text.ends_with("[lines 2 to 2 of 3, continue with offset 3]"));
    }
}
