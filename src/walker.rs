//! Directory walker with gitignore, depth limit, exclude globs, and type filter.
//!
//! We use the `ignore` crate (the same one `fd`, `ripgrep`, and `rg` use
//! under the hood) for the gitignore-aware walk, and fall back to the
//! simpler `walkdir` crate when `--no-gitignore` is set. Both walkers
//! produce a stream of entries that we then run through the same filter
//! pipeline.

use crate::cli::EntryType;
use crate::matcher::{Glob, Matcher};
use ignore::WalkBuilder;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Runtime options for a walk, distilled from [`crate::Cli`].
pub struct WalkOptions {
    /// Starting directory.
    pub root: PathBuf,
    /// Pattern + extension matcher.
    pub matcher: Matcher,
    /// Max recursion depth, counted from the root.
    pub max_depth: Option<usize>,
    /// Compiled exclude globs (tested against the filename).
    pub excludes: Vec<Glob>,
    /// File-type filter, if any.
    pub type_filter: Option<EntryType>,
    /// Whether to include hidden files (names starting with `.`).
    pub include_hidden: bool,
    /// Whether to honor .gitignore / .ignore files.
    pub respect_gitignore: bool,
}

/// Walk `opts.root` and return every matching entry path, as a path
/// relative to `opts.root`. Results are sorted for deterministic output;
/// fd itself does *not* sort (it streams), but determinism is much more
/// valuable for a teaching tool and for integration tests.
pub fn walk(opts: &WalkOptions) -> Vec<PathBuf> {
    let mut results: Vec<PathBuf> = if opts.respect_gitignore {
        walk_with_ignore(opts)
    } else {
        walk_plain(opts)
    };
    results.sort();
    results
}

fn walk_with_ignore(opts: &WalkOptions) -> Vec<PathBuf> {
    let mut builder = WalkBuilder::new(&opts.root);
    builder
        .hidden(!opts.include_hidden) // ignore-crate convention: `hidden(true)` *skips* hidden
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .require_git(false) // respect .gitignore even outside a git repo
        .parents(true);
    if let Some(d) = opts.max_depth {
        // ignore::WalkBuilder counts the root itself as depth 0.
        builder.max_depth(Some(d));
    }

    let mut out = Vec::new();
    for dent in builder.build().flatten() {
        // Skip the root itself; `fd` does not print it and it would make
        // `--type d` always include `.`.
        if dent.depth() == 0 {
            continue;
        }
        let path = dent.path();
        if let Some(rel) = accept(opts, path) {
            out.push(rel);
        }
    }
    out
}

fn walk_plain(opts: &WalkOptions) -> Vec<PathBuf> {
    let mut walker = WalkDir::new(&opts.root);
    if let Some(d) = opts.max_depth {
        walker = walker.max_depth(d);
    }
    let mut out = Vec::new();
    for entry in walker.into_iter().flatten() {
        if entry.depth() == 0 {
            continue;
        }
        let path = entry.path();
        if !opts.include_hidden && is_hidden(path) {
            continue;
        }
        if let Some(rel) = accept(opts, path) {
            out.push(rel);
        }
    }
    out
}

/// Decide whether `path` should appear in the output, and if so return
/// the path rewritten relative to the walk root.
///
/// This is the single chokepoint where all the filters apply, so adding a
/// new filter (e.g. `--size`) is a one-line change here.
fn accept(opts: &WalkOptions, path: &Path) -> Option<PathBuf> {
    // File type filter.
    if let Some(t) = opts.type_filter {
        let meta = match path.symlink_metadata() {
            Ok(m) => m,
            Err(_) => return None,
        };
        let ft = meta.file_type();
        let ok = match t {
            EntryType::F => ft.is_file(),
            EntryType::D => ft.is_dir(),
            EntryType::L => ft.is_symlink(),
        };
        if !ok {
            return None;
        }
    }

    // Exclude globs (checked against filename only).
    if !opts.excludes.is_empty() {
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            for g in &opts.excludes {
                if g.is_match(name) {
                    return None;
                }
            }
        }
    }

    // The primary pattern matcher.
    if !opts.matcher.is_match(path) {
        return None;
    }

    // Rewrite to a path relative to the root. If the path isn't under
    // the root (which should not happen) we fall back to the absolute path.
    let rel = path.strip_prefix(&opts.root).unwrap_or(path).to_path_buf();
    Some(rel)
}

/// Is `path`'s *last* component a hidden name (starts with a dot)?
///
/// Only used on the `--no-gitignore` code path; the ignore crate has its
/// own, far more sophisticated notion of hidden.
fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.starts_with('.') && s != "." && s != "..")
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn make_tree(dir: &Path) {
        fs::create_dir_all(dir.join("src/sub")).unwrap();
        fs::write(dir.join("src/main.rs"), "fn main() {}").unwrap();
        fs::write(dir.join("src/lib.rs"), "").unwrap();
        fs::write(dir.join("src/sub/nested.txt"), "").unwrap();
        fs::write(dir.join("README.md"), "# readme").unwrap();
        fs::write(dir.join(".gitignore"), "*.log\n").unwrap();
        fs::write(dir.join("debug.log"), "").unwrap();
        fs::write(dir.join(".hidden"), "").unwrap();
    }

    fn opts(root: PathBuf, pattern: &str) -> WalkOptions {
        WalkOptions {
            root,
            matcher: Matcher::new(pattern, false, None).unwrap(),
            max_depth: None,
            excludes: Vec::new(),
            type_filter: None,
            include_hidden: false,
            respect_gitignore: true,
        }
    }

    #[test]
    fn gitignore_is_respected_by_default() {
        let dir = tempdir().unwrap();
        make_tree(dir.path());

        let mut o = opts(dir.path().to_path_buf(), "");
        // Hidden also off by default → .gitignore and .hidden both skipped.
        let files = walk(&o);
        let names: Vec<_> = files.iter().map(|p| p.to_string_lossy().to_string()).collect();
        assert!(!names.iter().any(|n| n.contains("debug.log")));
        assert!(!names.iter().any(|n| n == ".hidden"));

        // Turn off gitignore and debug.log reappears.
        o.respect_gitignore = false;
        let names: Vec<_> = walk(&o)
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        assert!(names.iter().any(|n| n.ends_with("debug.log")));
    }

    #[test]
    fn depth_limit_zero_returns_nothing() {
        let dir = tempdir().unwrap();
        make_tree(dir.path());
        let mut o = opts(dir.path().to_path_buf(), "");
        o.max_depth = Some(0);
        assert_eq!(walk(&o), Vec::<PathBuf>::new());
    }

    #[test]
    fn depth_limit_one_returns_only_top_level() {
        let dir = tempdir().unwrap();
        make_tree(dir.path());
        let mut o = opts(dir.path().to_path_buf(), "");
        o.max_depth = Some(1);
        let names: Vec<_> = walk(&o)
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        assert!(names.contains(&"README.md".to_string()));
        assert!(names.contains(&"src".to_string()));
        assert!(!names.iter().any(|n| n.contains("main.rs")));
    }

    #[test]
    fn exclude_glob_drops_entries() {
        let dir = tempdir().unwrap();
        make_tree(dir.path());
        let mut o = opts(dir.path().to_path_buf(), "");
        o.excludes.push(Glob::new("*.md").unwrap());
        let names: Vec<_> = walk(&o)
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        assert!(!names.iter().any(|n| n.ends_with(".md")));
        assert!(names.iter().any(|n| n.ends_with("main.rs")));
    }

    #[test]
    fn type_filter_files_only() {
        let dir = tempdir().unwrap();
        make_tree(dir.path());
        let mut o = opts(dir.path().to_path_buf(), "");
        o.type_filter = Some(EntryType::F);
        for p in walk(&o) {
            let abs = dir.path().join(&p);
            assert!(abs.is_file(), "expected a file, got {p:?}");
        }
    }

    #[test]
    fn type_filter_dirs_only() {
        let dir = tempdir().unwrap();
        make_tree(dir.path());
        let mut o = opts(dir.path().to_path_buf(), "");
        o.type_filter = Some(EntryType::D);
        let names: Vec<_> = walk(&o)
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        assert!(names.iter().any(|n| n == "src"));
        assert!(names.iter().any(|n| n.contains("sub")));
        assert!(!names.iter().any(|n| n.contains("main.rs")));
    }

    #[test]
    fn hidden_flag_includes_dotfiles() {
        let dir = tempdir().unwrap();
        make_tree(dir.path());
        let mut o = opts(dir.path().to_path_buf(), "");
        o.include_hidden = true;
        let names: Vec<_> = walk(&o)
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        assert!(names.iter().any(|n| n == ".hidden"));
    }

    #[test]
    #[cfg(unix)]
    fn type_filter_symlinks_only() {
        use std::os::unix::fs::symlink;
        let dir = tempdir().unwrap();
        make_tree(dir.path());
        symlink(dir.path().join("README.md"), dir.path().join("readme_link")).unwrap();
        let mut o = opts(dir.path().to_path_buf(), "");
        o.type_filter = Some(EntryType::L);
        let names: Vec<_> = walk(&o)
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["readme_link".to_string()]);
    }
}
