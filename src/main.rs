//! Tiny glue layer: parse CLI → build options → walk → format → print.
//!
//! All the interesting work lives in `lib.rs` and its modules. This file
//! only exists to keep the binary small and the library testable.

use clap::Parser;
use fdlite::{
    cli::{Cli, EntryType},
    formatter::{Formatter, OutputStyle},
    matcher::{Glob, Matcher},
    walker::{walk, WalkOptions},
};
use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli) {
        Ok(code) => code,
        Err(msg) => {
            let _ = writeln!(io::stderr(), "fdlite: {msg}");
            ExitCode::from(2) // bad pattern / bad args
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    let matcher = Matcher::new(&cli.pattern, cli.glob, cli.extension.clone())?;

    let mut excludes = Vec::with_capacity(cli.exclude.len());
    for ex in &cli.exclude {
        excludes.push(Glob::new(ex)?);
    }

    let opts = WalkOptions {
        root: cli.path.clone(),
        matcher,
        max_depth: cli.depth,
        excludes,
        type_filter: cli.r#type.map(|t| match t {
            EntryType::F => EntryType::F,
            EntryType::D => EntryType::D,
            EntryType::L => EntryType::L,
        }),
        include_hidden: cli.hidden,
        respect_gitignore: !cli.no_gitignore,
    };

    if !opts.root.exists() {
        return Err(format!("path does not exist: {}", opts.root.display()));
    }

    let results = walk(&opts);

    let style = if cli.print0 {
        OutputStyle::Null
    } else {
        OutputStyle::Newline
    };
    let fmt = Formatter::new(style);

    let stdout = io::stdout();
    let mut lock = stdout.lock();
    fmt.write_all(&results, &mut lock)
        .map_err(|e| format!("write error: {e}"))?;

    // Exit 0 on any match, 1 on no matches. fd and grep both use this convention.
    Ok(if results.is_empty() {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    })
}
