use std::path::PathBuf;

use clap::{Parser, ValueEnum};

pub mod model;
pub mod readers;
pub mod writers;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Format {
    Json,
    Html,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Group {
    Category,
    Folder,
}

/// Merge and categorise browser bookmark exports into one katalog.
#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Args {
    /// Write here instead of stdout
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,

    /// json | html (default: -o extension .html/.htm → html, else json)
    #[arg(short, long, value_enum)]
    pub format: Option<Format>,

    /// category | folder
    #[arg(short, long, value_enum, default_value_t = Group::Category)]
    pub group: Group,

    /// Rules only; no download, no model
    #[arg(long)]
    pub no_model: bool,

    /// Overwrite existing output file
    #[arg(long)]
    pub force: bool,

    /// No summary on stderr
    #[arg(short, long)]
    pub quiet: bool,

    /// Input bookmark export files
    #[arg(required = true, value_name = "INPUT")]
    pub inputs: Vec<PathBuf>,
}

pub fn run(_args: &Args) -> anyhow::Result<()> {
    Ok(())
}
