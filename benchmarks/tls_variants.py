#!/usr/bin/env python3
"""Build isolated Scout TLS variants and separate binaries for the HTTPS fixture."""

import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import time


ROOT = Path(__file__).resolve().parent.parent
WORKSPACE_DIRS = ("scout", "scout_lib", "usr/bin/release")
VARIANTS = {"aws-lc": "rustls", "ring": "rustls-no-provider", "native-tls": "native-tls"}
BUILDER = "        let http = HttpClient::builder()"
FIXTURE_BUILDER = '''        let builder = HttpClient::builder();
        let builder = if let Ok(path) = std::env::var("SCOUT_BENCH_CA") {
            let pem = std::fs::read(path).expect("fixture CA");
            builder.tls_certs_only([reqwest::Certificate::from_pem(&pem).expect("fixture CA PEM")])
        } else {
            builder
        };
        let http = builder'''


def replace(path, old, new):
    contents = path.read_text()
    if contents.count(old) != 1:
        raise RuntimeError(f"experiment anchor changed: {path.name}")
    path.write_text(contents.replace(old, new))


def copy_workspace(target):
    for relative in ("Cargo.toml", "Cargo.lock", *WORKSPACE_DIRS):
        source, destination = ROOT / relative, target / relative
        if source.is_dir():
            shutil.copytree(source, destination, ignore=shutil.ignore_patterns("target"))
        else:
            shutil.copy2(source, destination)


def build_variants(output, features, jobs, offline):
    if any(output.is_relative_to(ROOT / relative) for relative in WORKSPACE_DIRS):
        raise ValueError("use an output directory outside the workspace sources")
    output.mkdir(parents=True, exist_ok=False)
    report = {}
    for label, backend in VARIANTS.items():
        target = output / label
        target.mkdir()
        copy_workspace(target)
        manifest = target / "scout_lib/Cargo.toml"
        client = target / "scout_lib/src/client.rs"
        replace(manifest, '  "rustls",', f'  "{backend}",')
        if label == "ring":
            with manifest.open("a") as stream:
                stream.write(
                    '\n[dependencies.rustls]\nversion = "0.23"\n'
                    'default-features = false\nfeatures = ["ring"]\n'
                )
            replace(client, BUILDER, "        let _ = rustls::crypto::ring::default_provider().install_default();\n" + BUILDER)

        env = dict(os.environ, CARGO_TARGET_DIR=str(target / "target"))
        binary = target / "target/release/scout"
        build = ["cargo", "build", "--release", "--jobs", str(jobs),
                 "-p", "scoutapm-cli", "--bin", "scout"]
        feature_args = ["--features", features] if features else []
        if offline:
            build.append("--offline")
        if label == "aws-lc":
            build.append("--locked")
        with (output / f"{label}-build.log").open("w") as log:
            started_at = datetime.now(timezone.utc).isoformat()
            started = time.monotonic()
            subprocess.run([*build, *feature_args], cwd=target, env=env, stdout=log,
                           stderr=subprocess.STDOUT, check=True)
            wall_seconds = time.monotonic() - started
        report[label] = {
            "started_at": started_at, "finished_at": datetime.now(timezone.utc).isoformat(),
            "wall_seconds": wall_seconds, "file_bytes": binary.stat().st_size,
            "command": [*build, *feature_args],
            "target_disk_bytes": int(subprocess.check_output(
                ["du", "-sk", str(binary.parent.parent)], text=True
            ).split()[0]) * 1024,
        }
        shutil.copy2(binary, output / f"{label}-scout")
        tree = ["cargo", "tree", "--locked", "--offline", "-p", "scoutapm-cli",
                "--edges", "normal,build", "--prefix", "none", "--format", "{p}", *feature_args]
        dependencies = subprocess.check_output(tree, cwd=target, env=env, text=True)
        (output / f"{label}-tree.txt").write_text("\n".join(sorted(set(dependencies.splitlines()))) + "\n")

        replace(client, BUILDER, FIXTURE_BUILDER)
        with (output / f"{label}-smoke-build.log").open("w") as log:
            subprocess.run([*build, *feature_args], cwd=target, env=env, stdout=log,
                           stderr=subprocess.STDOUT, check=True)
        shutil.copy2(binary, output / f"{label}-smoke")
    results = {
        "machine": f"{platform.system()} {platform.machine()} {platform.release()}",
        "repository": "amkisko/scout-cli.rs",
        "revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "features": features.split(",") if features else [],
        "samples": report,
    }
    (output / "builds.json").write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="directory to create for binaries and reports")
    parser.add_argument("--features", default="tui,cli-docs")
    parser.add_argument("--jobs", default=6, type=int)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    build_variants(args.output.resolve(), args.features, args.jobs, args.offline)
