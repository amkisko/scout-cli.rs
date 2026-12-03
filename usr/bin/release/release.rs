//! Release script: format check, clippy, test, then tag and publish.
//! Prefer `make release` from the repository root (runs this binary, then
//! `make clean`). `cargo run -p release` alone does not wipe `target/`.

use std::io::{self, Write};
use std::process::Command;

const GREEN: &str = "\x1b[0;32m";
const RED: &str = "\x1b[1;31m";
const YELLOW: &str = "\x1b[1;33m";
const NC: &str = "\x1b[0m";

fn main() {
    let root = std::env::current_dir().expect("current dir");
    let root_display = root.to_string_lossy();

    run_cmd(&root_display, "cargo", &["fmt", "--all", "--", "--check"]);
    run_cmd(
        &root_display,
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    );
    run_cmd(&root_display, "cargo", &["test", "--workspace"]);
    run_cmd(
        &root_display,
        "cargo",
        &["run", "-p", "release", "--bin", "check-loc"],
    );

    if let Err(mismatches) = release::check_packaging(&root) {
        eprintln!(
            "{}packaging is out of sync with workspace version:{}",
            RED, NC
        );
        for mismatch in mismatches {
            eprintln!("  - {mismatch}");
        }
        eprintln!(
            "{}Run `cargo run -p release --bin sync-packaging` and commit the changes before releasing.{}",
            YELLOW, NC
        );
        std::process::exit(1);
    }

    assert_clean_worktree(&root);

    let version = release::workspace_version(&root);
    release::require_changelog_version(&root, &version);
    println!("Ready to release version {}", version);
    print!("Continue? [Y/n] ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err()
        || (!line.trim().is_empty() && !line.trim().eq_ignore_ascii_case("y"))
    {
        println!("Exiting");
        std::process::exit(1);
    }

    publish_crate(&root_display, "scout_lib");
    publish_crate(&root_display, "scoutapm-cli");
    let tag = format!("v{version}");
    run_cmd(&root_display, "git", &["tag", &tag]);
    run_cmd(
        &root_display,
        "git",
        &["push", "origin", "HEAD", &format!("refs/tags/{tag}")],
    );
    if Command::new("gh").arg("--version").output().is_ok() {
        run_cmd(
            &root_display,
            "gh",
            &["release", "create", &tag, "--generate-notes"],
        );
    } else {
        eprintln!(
            "{}gh CLI not found, skipping GitHub release creation{}",
            YELLOW, NC
        );
    }
    println!("{}Release {version} completed!{}", GREEN, NC);
}

fn assert_clean_worktree(root: &std::path::Path) {
    let output = Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=all"])
        .current_dir(root)
        .output()
        .expect("git status");
    if !output.status.success() {
        eprintln!("{}git status failed{}", RED, NC);
        std::process::exit(1);
    }
    if !output.stdout.is_empty() {
        eprintln!(
            "{}git working directory not clean, please commit your changes first{}",
            RED, NC
        );
        eprintln!(
            "{}Note: cargo fmt may have modified files. Review and commit changes before releasing.{}",
            YELLOW, NC
        );
        std::process::exit(1);
    }
}

fn publish_crate(root: &str, package: &str) {
    let args = ["publish", "-p", package, "--allow-dirty"];
    let display = format!("cargo {}", args.join(" "));
    eprintln!("{}{display}{NC}", GREEN);
    let output = Command::new("cargo")
        .args(args)
        .current_dir(root)
        .output()
        .expect("run cargo publish");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    print!("{}", stdout);
    eprint!("{}", stderr);
    if output.status.success() {
        return;
    }
    let combined = format!("{stdout}{stderr}");
    if combined.contains("already uploaded") || combined.contains("already exists") {
        eprintln!(
            "{}{package} already on crates.io for this version; continuing{}",
            YELLOW, NC
        );
        return;
    }
    eprintln!("{}Command failed: {display}{}", RED, NC);
    std::process::exit(1);
}

fn run_cmd(root: &str, bin: &str, args: &[&str]) {
    let display = format!("{bin} {}", args.join(" "));
    eprintln!("{}{display}{NC}", GREEN);
    let status = Command::new(bin)
        .args(args)
        .current_dir(root)
        .status()
        .expect("run command");
    if !status.success() {
        eprintln!("{}Command failed: {display}{}", RED, NC);
        std::process::exit(1);
    }
}
