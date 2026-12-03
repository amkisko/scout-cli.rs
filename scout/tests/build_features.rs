use assert_cmd::Command;
use predicates::prelude::*;

#[cfg(not(feature = "tui"))]
#[test]
fn slim_build_requires_a_subcommand() {
    Command::cargo_bin("scout")
        .unwrap()
        .assert()
        .code(2)
        .stderr(predicate::str::contains("Usage: scout"));
}

#[cfg(not(feature = "tui"))]
#[test]
fn slim_build_rejects_tui_options() {
    Command::cargo_bin("scout")
        .unwrap()
        .args(["--tab", "errors"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("unexpected argument '--tab'"));
}

#[cfg(not(feature = "cli-docs"))]
#[test]
fn slim_build_rejects_document_generators() {
    for subcommand in ["completions", "man"] {
        Command::cargo_bin("scout")
            .unwrap()
            .arg(subcommand)
            .assert()
            .code(2)
            .stderr(predicate::str::contains(format!(
                "unrecognized subcommand '{subcommand}'"
            )));
    }
}

#[cfg(feature = "tui")]
#[test]
fn no_input_blocks_default_tui() {
    Command::cargo_bin("scout")
        .unwrap()
        .arg("--no-input")
        .assert()
        .failure()
        .stderr(predicate::str::contains("Interactive mode disabled"));
}

#[cfg(feature = "cli-docs")]
#[test]
fn completions_bash_generates_script() {
    Command::cargo_bin("scout")
        .unwrap()
        .arg("completions")
        .arg("bash")
        .assert()
        .success()
        .stdout(predicate::str::contains("_scout"));
}

#[cfg(feature = "cli-docs")]
#[test]
fn man_command_prints_roff() {
    Command::cargo_bin("scout")
        .unwrap()
        .arg("man")
        .assert()
        .success()
        .stdout(predicate::str::contains(".TH"));
}
