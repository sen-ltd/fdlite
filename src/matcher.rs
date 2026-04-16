//! Pattern matching: regex (default) or glob.
//!
//! A [`Matcher`] is constructed once from CLI flags and then asked
//! `matcher.is_match(path)` for every walked entry. Both branches share a
//! trait object so the walker never has to know which dialect is in use.

use regex::Regex;
use std::path::Path;

/// Something that decides whether a path string is a match.
trait PathMatch: Send + Sync {
    fn matches(&self, s: &str) -> bool;
}

impl PathMatch for Regex {
    fn matches(&self, s: &str) -> bool {
        self.is_match(s)
    }
}

/// A glob matcher built from a very small glob grammar: `*`, `?`, `[abc]`.
///
/// We intentionally do *not* depend on the `globset` crate here — the point
/// of this project is to show how small the problem is when you only need
/// single-segment globs like `*.rs` or `test_*`. For the `--exclude` flag
/// in the walker we use the same tiny engine.
pub struct Glob(Regex);

impl Glob {
    /// Compile a glob pattern into a regex. Matches against the *full* string.
    pub fn new(pat: &str) -> Result<Self, String> {
        let re = glob_to_regex(pat);
        let compiled =
            Regex::new(&re).map_err(|e| format!("invalid glob {pat:?}: {e}"))?;
        Ok(Glob(compiled))
    }

    /// Does this glob match the given string?
    pub fn is_match(&self, s: &str) -> bool {
        self.0.is_match(s)
    }
}

impl PathMatch for Glob {
    fn matches(&self, s: &str) -> bool {
        self.0.is_match(s)
    }
}

/// Convert a glob pattern into an anchored regex source string.
///
/// Supports:
///   * `*`      → any run of characters (including empty)
///   * `?`      → exactly one character
///   * `[...]`  → character class, passed through
///   * everything else is escaped as a regex literal
pub fn glob_to_regex(pat: &str) -> String {
    let mut out = String::with_capacity(pat.len() + 4);
    out.push('^');
    let mut chars = pat.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' => out.push_str(".*"),
            '?' => out.push('.'),
            '[' => {
                out.push('[');
                for c2 in chars.by_ref() {
                    out.push(c2);
                    if c2 == ']' {
                        break;
                    }
                }
            }
            '.' | '+' | '(' | ')' | '{' | '}' | '^' | '$' | '|' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            other => out.push(other),
        }
    }
    out.push('$');
    out
}

/// A compiled pattern matcher. Holds a regex *and* an optional extra
/// extension constraint, both of which must match for `is_match` to return
/// true. The extension is intentionally kept separate from the primary
/// pattern so users can say `fdlite 'test_.*' -e rs` without having to
/// reach for a regex that anchors both ends.
pub struct Matcher {
    primary: Box<dyn PathMatch>,
    extension: Option<String>,
}

impl Matcher {
    /// Build a matcher from a raw pattern string.
    ///
    /// * `pattern` — may be empty, in which case everything matches.
    /// * `as_glob` — if true, parse as a glob; otherwise as a regex.
    /// * `extension` — if `Some("rs")`, adds an anchored `.rs` suffix check.
    pub fn new(pattern: &str, as_glob: bool, extension: Option<String>) -> Result<Self, String> {
        let primary: Box<dyn PathMatch> = if pattern.is_empty() {
            // Empty regex matches every string — cheapest possible "true".
            Box::new(Regex::new("").map_err(|e| e.to_string())?)
        } else if as_glob {
            Box::new(Glob::new(pattern)?)
        } else {
            Box::new(Regex::new(pattern).map_err(|e| format!("invalid regex {pattern:?}: {e}"))?)
        };
        Ok(Matcher { primary, extension })
    }

    /// Does this matcher accept `path`?
    ///
    /// The primary pattern is tested against the *file name* only, matching
    /// `fd`'s default behavior. This keeps `fdlite 'main'` from returning
    /// every file under a directory named `main/`.
    pub fn is_match(&self, path: &Path) -> bool {
        let name = match path.file_name().and_then(|s| s.to_str()) {
            Some(n) => n,
            None => return false,
        };
        if !self.primary.matches(name) {
            return false;
        }
        if let Some(ext) = &self.extension {
            match path.extension().and_then(|s| s.to_str()) {
                Some(actual) => return actual == ext,
                None => return false,
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn regex_matches_filename() {
        let m = Matcher::new(r"^main", false, None).unwrap();
        assert!(m.is_match(&PathBuf::from("src/main.rs")));
        assert!(!m.is_match(&PathBuf::from("src/lib.rs")));
    }

    #[test]
    fn empty_pattern_matches_everything() {
        let m = Matcher::new("", false, None).unwrap();
        assert!(m.is_match(&PathBuf::from("anything.txt")));
        assert!(m.is_match(&PathBuf::from("weird name")));
    }

    #[test]
    fn glob_star_extension() {
        let m = Matcher::new("*.rs", true, None).unwrap();
        assert!(m.is_match(&PathBuf::from("main.rs")));
        assert!(m.is_match(&PathBuf::from("deep/path/lib.rs")));
        assert!(!m.is_match(&PathBuf::from("main.rsx")));
    }

    #[test]
    fn glob_question_mark_is_single_char() {
        let m = Matcher::new("a?c", true, None).unwrap();
        assert!(m.is_match(&PathBuf::from("abc")));
        assert!(m.is_match(&PathBuf::from("a_c")));
        assert!(!m.is_match(&PathBuf::from("ac")));
        assert!(!m.is_match(&PathBuf::from("abbc")));
    }

    #[test]
    fn glob_character_class() {
        let m = Matcher::new("[ab]*.md", true, None).unwrap();
        assert!(m.is_match(&PathBuf::from("alpha.md")));
        assert!(m.is_match(&PathBuf::from("beta.md")));
        assert!(!m.is_match(&PathBuf::from("gamma.md")));
    }

    #[test]
    fn extension_filter_standalone() {
        let m = Matcher::new("", false, Some("md".into())).unwrap();
        assert!(m.is_match(&PathBuf::from("README.md")));
        assert!(!m.is_match(&PathBuf::from("README")));
        assert!(!m.is_match(&PathBuf::from("file.txt")));
    }

    #[test]
    fn extension_combined_with_regex() {
        let m = Matcher::new("^test_", false, Some("rs".into())).unwrap();
        assert!(m.is_match(&PathBuf::from("tests/test_foo.rs")));
        assert!(!m.is_match(&PathBuf::from("tests/foo.rs")));
        assert!(!m.is_match(&PathBuf::from("tests/test_foo.py")));
    }

    #[test]
    fn invalid_regex_rejected() {
        assert!(Matcher::new("[unclosed", false, None).is_err());
    }

    #[test]
    fn glob_to_regex_escapes_dots() {
        let re = glob_to_regex("*.rs");
        assert_eq!(re, r"^.*\.rs$");
    }

    #[test]
    fn regex_matches_on_name_not_parent_dirs() {
        // If the primary pattern matched the full path, "src" would match
        // anything under src/. That surprises people, so we match on the
        // filename instead.
        let m = Matcher::new("^src$", false, None).unwrap();
        assert!(!m.is_match(&PathBuf::from("src/main.rs")));
        assert!(m.is_match(&PathBuf::from("src")));
    }
}
