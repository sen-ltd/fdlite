//! Extra pure-matcher tests, covering edges not worth binary-starting for.

use fdlite::matcher::{glob_to_regex, Glob, Matcher};
use std::path::PathBuf;

#[test]
fn glob_matches_full_string_not_substring() {
    // `*.rs` should match `main.rs` but not the literal text `main.rsx`.
    let g = Glob::new("*.rs").unwrap();
    assert!(g.is_match("main.rs"));
    assert!(!g.is_match("main.rsx"));
    assert!(!g.is_match("xmain.rs_extra"));
}

#[test]
fn glob_to_regex_escapes_regex_metacharacters() {
    // A glob with literal `+` should not be treated as a regex quantifier.
    let re = glob_to_regex("a+b");
    assert_eq!(re, r"^a\+b$");
}

#[test]
fn matcher_regex_then_extension_is_an_and() {
    // Filename must start with `f` AND have extension `rs`.
    let m = Matcher::new("^f", false, Some("rs".into())).unwrap();
    assert!(m.is_match(&PathBuf::from("foo.rs")));
    assert!(!m.is_match(&PathBuf::from("foo.py")));
    assert!(!m.is_match(&PathBuf::from("bar.rs")));
}
