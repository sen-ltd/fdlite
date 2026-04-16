//! Integration tests that exercise the real `fdlite` binary against a
//! fixture tree built in a tempdir.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_fdlite"))
}

fn build_fixture() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src/sub")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
    fs::write(root.join("src/lib.rs"), "").unwrap();
    fs::write(root.join("src/sub/nested.txt"), "").unwrap();
    fs::write(root.join("src/sub/other.rs"), "").unwrap();
    fs::write(root.join("README.md"), "# readme").unwrap();
    fs::write(root.join(".gitignore"), "*.log\n").unwrap();
    fs::write(root.join("debug.log"), "").unwrap();
    fs::write(root.join(".hidden"), "").unwrap();
    dir
}

fn run_at(root: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(bin())
        .args(args)
        .arg(root)
        .output()
        .expect("failed to run fdlite");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn exit_zero_and_lists_matches_with_extension_filter() {
    let dir = build_fixture();
    let (code, stdout, _err) = run_at(dir.path(), &["", "--extension", "rs"]);
    assert_eq!(code, 0);
    let lines: Vec<_> = stdout.lines().collect();
    assert!(lines.iter().any(|l| l.ends_with("main.rs")));
    assert!(lines.iter().any(|l| l.ends_with("lib.rs")));
    assert!(lines.iter().any(|l| l.ends_with("other.rs")));
    assert!(!stdout.contains("README.md"));
}

#[test]
fn exit_one_when_nothing_matches() {
    let dir = build_fixture();
    let (code, stdout, _err) = run_at(dir.path(), &["definitely_not_there"]);
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
}

#[test]
fn exit_two_on_bad_regex() {
    let dir = build_fixture();
    let (code, _stdout, stderr) = run_at(dir.path(), &["[unclosed"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("fdlite:"));
}

#[test]
fn exit_two_on_missing_path() {
    let out = Command::new(bin())
        .args(["anything", "/definitely/not/here/__fdlite__"])
        .output()
        .expect("run");
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn gitignore_hides_debug_log_by_default() {
    let dir = build_fixture();
    let (_code, stdout, _err) = run_at(dir.path(), &[""]);
    assert!(!stdout.contains("debug.log"));
}

#[test]
fn no_gitignore_flag_surfaces_debug_log() {
    let dir = build_fixture();
    let (_code, stdout, _err) = run_at(dir.path(), &["", "--no-gitignore", "--hidden"]);
    assert!(stdout.contains("debug.log"));
}

#[test]
fn glob_pattern_works_with_flag() {
    let dir = build_fixture();
    let (code, stdout, _err) = run_at(dir.path(), &["*.md", "--glob"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("README.md"));
    assert!(!stdout.contains("main.rs"));
}

#[test]
fn print0_uses_nul_separator() {
    let dir = build_fixture();
    let out = Command::new(bin())
        .args(["", "--extension", "rs", "--print0"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.contains(&0u8));
    // No newlines, since every record terminates with NUL.
    assert!(!out.stdout.contains(&b'\n'));
}

#[test]
fn depth_limit_one_excludes_nested_files() {
    let dir = build_fixture();
    let (_code, stdout, _err) = run_at(dir.path(), &["", "--depth", "1"]);
    assert!(stdout.contains("README.md"));
    assert!(stdout.contains("src"));
    assert!(!stdout.contains("main.rs"));
    assert!(!stdout.contains("nested.txt"));
}

#[test]
fn exclude_glob_drops_md_files() {
    let dir = build_fixture();
    let (_code, stdout, _err) = run_at(dir.path(), &["", "--exclude", "*.md"]);
    assert!(!stdout.contains("README.md"));
    assert!(stdout.contains("main.rs"));
}

#[test]
fn type_filter_dirs_lists_directories() {
    let dir = build_fixture();
    let (code, stdout, _err) = run_at(dir.path(), &["", "--type", "d"]);
    assert_eq!(code, 0);
    let lines: Vec<_> = stdout.lines().collect();
    assert!(lines.iter().any(|l| l == &"src"));
    assert!(lines.iter().any(|l| l.contains("sub")));
    assert!(!lines.iter().any(|l| l.ends_with(".rs")));
}

#[test]
fn hidden_flag_includes_dotfiles() {
    let dir = build_fixture();
    let (_code, stdout, _err) = run_at(dir.path(), &["", "--hidden", "--no-gitignore"]);
    assert!(stdout.contains(".hidden"));
}
