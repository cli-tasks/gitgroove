//! Tests funcionales de la CLI: ayuda, versión, errores y subcomandos.
use assert_cmd::Command;
use predicates::prelude::*;

fn bin() -> Command {
    Command::cargo_bin("gitgroove").unwrap()
}

#[test]
fn help_lists_subcommands() {
    let assert = bin().arg("--help").assert().success();
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(out.contains("Usage"), "help should contain Usage:\n{out}");
    assert!(out.contains("sonify"), "help should list subcommand sonify");
    assert!(
        out.contains("timeline"),
        "help should list subcommand timeline"
    );
    assert!(
        out.contains("authors"),
        "help should list subcommand authors"
    );
}

#[test]
fn version_flag_prints_version() {
    bin()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"\d+\.\d+\.\d+").unwrap());
}

#[test]
fn unknown_subcommand_is_rejected() {
    bin().arg("definitely-not-a-subcommand").assert().failure();
}

#[test]
fn unknown_flag_is_rejected() {
    bin().arg("--definitely-not-a-flag").assert().failure();
}
