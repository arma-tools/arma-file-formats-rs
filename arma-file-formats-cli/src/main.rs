//! `aff`, a command line tool to look into the files of Arma and Enfusion games.

mod archive;
mod commands;
mod info;
mod mcp;
mod text;

use std::{
    io::{self, BufWriter, ErrorKind, Write},
    path::PathBuf,
    process::ExitCode,
};

use anyhow::Result;
use clap::{Parser, Subcommand};
use serde_json::json;

use crate::{
    commands::message,
    text::{clean, summary},
};

/// Look into the files of Arma and Enfusion games
#[derive(Parser)]
#[command(name = "aff", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Recognize a file and summarize it
    Info {
        file: PathBuf,
        /// Look at this file inside of the archive FILE
        path: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// List the files in a PBO or PAK with their unpacked sizes
    Ls {
        archive: PathBuf,
        /// Part of the path, or the whole path with `*` and `?`, ignoring case
        pattern: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Print a text file, rapified configs as their source
    Cat {
        file: PathBuf,
        /// Print this file inside of the archive FILE
        path: Option<String>,
        /// Print the contents as they are, also of binary files
        #[arg(long)]
        raw: bool,
    },
    /// Unpack files of a PBO or PAK, with their folders
    Extract {
        archive: PathBuf,
        /// Folder to write to
        out: PathBuf,
        /// Part of the path, or the whole path with `*` and `?`, ignoring case
        pattern: Option<String>,
        /// Overwrite files that exist
        #[arg(short, long)]
        force: bool,
    },
    /// Serve the other commands as tools over the Model Context Protocol, on stdin and stdout
    Mcp,
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(code) => code,
        // A closed pipe, as in `aff ls x.pbo | head`
        Err(error)
            if error
                .downcast_ref::<io::Error>()
                .is_some_and(|error| error.kind() == ErrorKind::BrokenPipe) =>
        {
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {}", message(&error));
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<ExitCode> {
    // Writes to stdout from other threads, before it is locked here
    if matches!(command, Command::Mcp) {
        mcp::serve()?;
        return Ok(ExitCode::SUCCESS);
    }

    let mut code = ExitCode::SUCCESS;
    let mut out = BufWriter::new(io::stdout().lock());
    match command {
        Command::Info { file, path, json } => {
            let info = commands::info(&file, path.as_deref())?;
            if json {
                writeln!(out, "{}", serde_json::to_string_pretty(&info)?)?;
            } else {
                write!(out, "{}", summary(&info))?;
            }
        }
        Command::Ls {
            archive,
            pattern,
            json,
        } => {
            let entries = commands::ls(&archive, pattern.as_deref())?;
            if json {
                let entries: Vec<_> = entries
                    .iter()
                    .map(|entry| {
                        json!({
                            "path": entry.path,
                            "size": entry.size,
                            "stored_size": entry.stored_size,
                            "timestamp": entry.timestamp.map(|t| t.to_string()),
                        })
                    })
                    .collect();
                writeln!(out, "{}", serde_json::to_string_pretty(&entries)?)?;
            } else {
                for entry in entries {
                    writeln!(out, "{:>10}  {}", entry.size, clean(&entry.path))?;
                }
            }
        }
        Command::Cat { file, path, raw } => {
            if raw {
                out.write_all(&commands::read(&file, path.as_deref())?)?;
            } else {
                out.write_all(commands::cat(&file, path.as_deref())?.as_bytes())?;
            }
        }
        Command::Extract {
            archive,
            out: folder,
            pattern,
            force,
        } => {
            let result = commands::extract(&archive, &folder, pattern.as_deref(), force)?;
            writeln!(
                out,
                "{} files, {} bytes written to {}",
                result.files.len(),
                result.bytes,
                folder.display()
            )?;
            for (path, error) in &result.failed {
                eprintln!("error: {}: {error}", clean(path));
                code = ExitCode::FAILURE;
            }
        }
        Command::Mcp => {}
    }
    out.flush()?;
    Ok(code)
}
