//! Integration tests for the `toml-query` binary.
//!
//! We write a sample Cargo.toml into a tempdir for each test, invoke the
//! compiled binary via `assert_cmd`, and assert on stdout, stderr, and exit
//! codes.

use assert_cmd::prelude::*;
use predicates::prelude::*;
use std::fs;
use std::io::Write;
use std::process::Command;
use tempfile::tempdir;

const SAMPLE: &str = r#"[package]
name = "example"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = { version = "1.0", features = ["derive"] }
toml = "0.8"

[[bin]]
name = "myapp"
path = "src/main.rs"

[[bin]]
name = "helper"
path = "src/helper.rs"

[profile.release]
opt-level = "z"
lto = true
"#;

fn write_sample() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("Cargo.toml");
    fs::write(&path, SAMPLE).unwrap();
    (dir, path)
}

fn cmd() -> Command {
    Command::cargo_bin("toml-query").unwrap()
}

#[test]
fn simple_string_lookup() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("package.name")
        .assert()
        .success()
        .stdout("example\n");
}

#[test]
fn nested_string_lookup() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("dependencies.toml")
        .assert()
        .success()
        .stdout("0.8\n");
}

#[test]
fn inline_table_member() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("dependencies.serde.version")
        .assert()
        .success()
        .stdout("1.0\n");
}

#[test]
fn array_of_tables_index() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("bin[0].name")
        .assert()
        .success()
        .stdout("myapp\n");

    cmd()
        .arg(&p)
        .arg("bin[1].name")
        .assert()
        .success()
        .stdout("helper\n");
}

#[test]
fn raw_table_is_json() {
    let (_d, p) = write_sample();
    let out = cmd().arg(&p).arg("package").output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8(out.stdout).unwrap();
    assert!(s.contains("\"name\""));
    assert!(s.contains("\"example\""));
}

#[test]
fn json_format_flag() {
    let (_d, p) = write_sample();
    let out = cmd()
        .arg(&p)
        .arg("package")
        .arg("--format")
        .arg("json")
        .output()
        .unwrap();
    let s = String::from_utf8(out.stdout).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(s.trim()).unwrap();
    assert_eq!(parsed["name"], "example");
    assert_eq!(parsed["version"], "0.1.0");
}

#[test]
fn toml_format_flag() {
    let (_d, p) = write_sample();
    let out = cmd()
        .arg(&p)
        .arg("profile.release")
        .arg("--format")
        .arg("toml")
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8(out.stdout).unwrap();
    assert!(s.contains("opt-level"));
    assert!(s.contains("lto"));
}

#[test]
fn keys_sorted_output() {
    let (_d, p) = write_sample();
    let out = cmd()
        .arg(&p)
        .arg("--keys")
        .arg("dependencies")
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = s.trim().split('\n').collect();
    assert_eq!(lines, vec!["serde", "toml"]);
}

#[test]
fn length_of_array_of_tables() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("--length")
        .arg("bin")
        .assert()
        .success()
        .stdout("2\n");
}

#[test]
fn length_of_table() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("--length")
        .arg("dependencies")
        .assert()
        .success()
        .stdout("2\n");
}

#[test]
fn exists_true_is_exit_zero() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("--exists")
        .arg("package.name")
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

#[test]
fn exists_false_is_exit_one() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("--exists")
        .arg("package.nope")
        .assert()
        .code(1);
}

#[test]
fn not_found_is_exit_one() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("package.nope.here")
        .assert()
        .code(1);
}

#[test]
fn default_fallback_prints_and_exits_zero() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("package.nope")
        .arg("--default")
        .arg("fallback")
        .assert()
        .success()
        .stdout("fallback\n");
}

#[test]
fn default_not_used_when_found() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("package.name")
        .arg("--default")
        .arg("fallback")
        .assert()
        .success()
        .stdout("example\n");
}

#[test]
fn edit_modifies_in_place() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("package.name")
        .arg("--edit")
        .arg("renamed")
        .assert()
        .success();
    // Re-read via CLI and check.
    cmd()
        .arg(&p)
        .arg("package.name")
        .assert()
        .success()
        .stdout("renamed\n");
}

#[test]
fn edit_typed_int() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("package.revision")
        .arg("--edit")
        .arg("42")
        .arg("--type")
        .arg("int")
        .assert()
        .success();
    cmd()
        .arg(&p)
        .arg("package.revision")
        .assert()
        .success()
        .stdout("42\n");
}

#[test]
fn edit_typed_bool() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("package.published")
        .arg("--edit")
        .arg("true")
        .arg("--type")
        .arg("bool")
        .assert()
        .success();
    cmd()
        .arg(&p)
        .arg("package.published")
        .assert()
        .success()
        .stdout("true\n");
}

#[test]
fn edit_typed_json_array() {
    let (_d, p) = write_sample();
    cmd()
        .arg(&p)
        .arg("package.authors")
        .arg("--edit")
        .arg(r#"["alice", "bob"]"#)
        .arg("--type")
        .arg("json")
        .assert()
        .success();
    cmd()
        .arg(&p)
        .arg("--length")
        .arg("package.authors")
        .assert()
        .success()
        .stdout("2\n");
}

#[test]
fn stdin_mode_reads_dash() {
    let mut child = cmd()
        .arg("-")
        .arg("package.name")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(SAMPLE.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "example\n");
}

#[test]
fn bad_toml_exit_two() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("bad.toml");
    fs::write(&path, "not valid toml {{{ =").unwrap();
    cmd().arg(&path).arg("package.name").assert().code(2);
}

#[test]
fn bad_path_exit_two() {
    let (_d, p) = write_sample();
    cmd().arg(&p).arg("a.").assert().code(2);
}

#[test]
fn length_on_scalar_exit_two() {
    let (_d, p) = write_sample();
    // package.name is a string, length should error out as type mismatch.
    cmd()
        .arg(&p)
        .arg("--length")
        .arg("package.name")
        .assert()
        .code(2);
}

#[test]
fn missing_file_exit_two() {
    cmd()
        .arg("/nonexistent/does/not/exist.toml")
        .arg("package.name")
        .assert()
        .code(2);
}

#[test]
fn help_flag_prints_usage() {
    cmd()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("toml-query"));
}
