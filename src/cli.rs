//! Command-line interface definition (clap derive).

use clap::{Parser, ValueEnum};
use std::path::PathBuf;

/// File-type filter, matching fd's `--type` flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum EntryType {
    /// Regular files only.
    F,
    /// Directories only.
    D,
    /// Symbolic links only.
    L,
}

/// fdlite command-line interface.
#[derive(Debug, Parser)]
#[command(
    name = "fdlite",
    version,
    about = "A minimal fd-style file finder (regex or glob, gitignore-aware)",
    long_about = "fdlite is a teaching subset of fd. It walks a directory tree, \
                  filters entries by regex (default) or glob, honors .gitignore, \
                  and prints matches one per line."
)]
pub struct Cli {
    /// Pattern to match against the entry's path or filename.
    ///
    /// Regex by default. With `--glob` this is interpreted as a glob pattern.
    /// An empty pattern matches everything.
    pub pattern: String,

    /// Directory to search. Defaults to the current directory.
    #[arg(default_value = ".")]
    pub path: PathBuf,

    /// Treat the pattern as a glob instead of a regex.
    #[arg(short = 'g', long)]
    pub glob: bool,

    /// Restrict results to files, directories, or symlinks.
    #[arg(short = 't', long, value_enum)]
    pub r#type: Option<EntryType>,

    /// Match only entries whose filename ends in `.EXT` (case-sensitive).
    ///
    /// Equivalent to appending `\.EXT$` to the pattern. Can be combined with
    /// a pattern; both must match.
    #[arg(short = 'e', long)]
    pub extension: Option<String>,

    /// Include hidden files and directories.
    #[arg(short = 'H', long)]
    pub hidden: bool,

    /// Do not read `.gitignore` / `.ignore` files.
    #[arg(long)]
    pub no_gitignore: bool,

    /// Maximum directory depth to descend (0 = only the starting dir itself).
    #[arg(short = 'd', long)]
    pub depth: Option<usize>,

    /// Exclude entries matching this glob. May be repeated.
    #[arg(short = 'E', long)]
    pub exclude: Vec<String>,

    /// Separate matches with NUL (`\0`) instead of newline (for `xargs -0`).
    #[arg(short = '0', long)]
    pub print0: bool,
}
