#!/usr/bin/env python3
"""Measure release scout diff against repeatable local archive fixtures."""

import argparse
import hashlib
import json
import os
import platform
import statistics
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path


def sample(argv, env, output):
    with output.open("wb") as stream:
        started = time.monotonic_ns()
        with subprocess.Popen(argv, env=env, stdout=stream, stderr=subprocess.PIPE) as child:
            # stderr must drain before waiting, even if scout emits a large error.
            error = child.stderr.read()
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
        wall_ms = (time.monotonic_ns() - started) / 1e6
    if child.returncode or error:
        raise RuntimeError(f"{argv}: exit {child.returncode}: {error.decode(errors='replace')}")
    with output.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    return {
        "wall_ms": wall_ms,
        "cpu_ms": (usage.ru_utime + usage.ru_stime) * 1000,
        "peak_rss_bytes": usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024),
        "output_bytes": output.stat().st_size,
        "output_sha256": digest,
    }


def calibrate(output):
    idle, busy = (
        sample([sys.executable, "-c", code], os.environ, output)
        for code in (
            "import time; time.sleep(.08)",
            "import time; data = bytearray(32 * 1024**2); "
            "end = time.process_time() + .08;\nwhile time.process_time() < end: pass\nprint(42)",
        )
    )
    if not (
        idle["wall_ms"] - idle["cpu_ms"] >= 65
        and busy["cpu_ms"] - idle["cpu_ms"] >= 60
        and busy["peak_rss_bytes"] - idle["peak_rss_bytes"] >= 16 * 1024**2
        and busy["output_bytes"] == 3
        and busy["output_sha256"] == hashlib.sha256(b"42\n").hexdigest()
    ):
        raise RuntimeError(f"calibration failed: {idle=} {busy=}")
    return {"idle": idle, "busy": busy}


def write_fixtures(root, case, load):
    target = root / "apps" / "42"
    if case == "metrics":
        target /= "metrics/response_time/buckets"
        args = ["metrics", "42", "response_time", "--left-date", "2026-01-01",
                "--right-date", "2026-01-08"]
    else:
        target /= "jobs/ranges"
        args = ["jobs", "42"]
    target.mkdir(parents=True, exist_ok=True)
    total_bytes = 0
    for side, start, end in (("left", 1, 2), ("right", 8, 9)):
        date = f"2026-01-{start:02}"
        shift = int(side == "right")
        if case == "metrics":
            name = date
            data = {f"series/{index}": [] for index in range(8)}
            for index in range(load):
                data[f"series/{index % 8}"].append([index, index + shift])
            fixture = {"metric_type": "response_time", "date": date, "series": data}
        else:
            window_from = f"{date}T00:00:00Z"
            window_to = f"2026-01-{end:02}T00:00:00Z"
            name = f"202601{start:02}T000000Z__202601{end:02}T000000Z"
            args.extend([f"--{side}-from", window_from, f"--{side}-to", window_to])
            fixture = {
                "resource": "jobs", "from": window_from, "to": window_to,
                "fetched_at": window_to, "data": {"results": {"jobs": [
                    {"full_name": f"default/Worker{index + shift:06}",
                     "throughput": index + shift * (2 if case == "jobs-dense" else 1),
                     "execution_time": 10 + index + shift * (2 if case == "jobs-dense" else 1),
                     "latency": index + shift,
                     "details": {"queue": "default", "samples": [1, 2, 3, 4]}}
                    for index in range(load)
                ]}},
            }
        path = target / f"{name}.json"
        path.write_text(json.dumps(fixture, separators=(",", ":"), ensure_ascii=False))
        total_bytes += path.stat().st_size
    return args, total_bytes


def run(options, temp):
    env = {"SCOUT_HOME": str(temp), "SCOUT_ARCHIVE_HOME": str(temp), "LC_ALL": "C"}
    binaries = dict((label, str(Path(path).resolve())) for label, path in options.binaries)
    report = {
        "started_at": datetime.now(timezone.utc).isoformat(),
        "repository": "amkisko/scout-cli.rs",
        "revision": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=Path(__file__).resolve().parent, text=True
        ).strip(),
        "machine": f"{platform.system()} {platform.machine()} {platform.release()}",
        "network": "not_in_scope",
        "output_format": options.format,
        "memory_probe": "process_lifetime",
        "binary_bytes": {label: Path(path).stat().st_size for label, path in binaries.items()},
        "cases": [],
    }
    output = temp / "stdout"
    for case in options.cases:
        for load in options.loads:
            args, fixture_bytes = write_fixtures(temp, case, load)
            samples = {label: [] for label in binaries}
            labels = list(binaries)
            expected_digest = None
            expected_changes = {"jobs-dense": 2 * load, "jobs-sparse": 2, "metrics": min(load, 8)}[case]
            for round_number in range(options.samples + 1):
                order = labels[round_number % len(labels):] + labels[:round_number % len(labels)]
                for label in order:
                    result = sample([binaries[label], "diff", *args, f"--{options.format}"], env, output)
                    if expected_digest is None:
                        report_data = json.loads(output.read_bytes())
                        if len(report_data["changes"]) != expected_changes:
                            raise RuntimeError(f"{case} {load}: expected {expected_changes} changes")
                        expected_digest = result["output_sha256"]
                    if result["output_sha256"] != expected_digest:
                        raise RuntimeError(f"{label} {case} {load}: diff output changed")
                    if round_number:
                        samples[label].append(result)
            metrics = ("wall_ms", "cpu_ms", "peak_rss_bytes")
            medians = {
                label: {metric: statistics.median(row[metric] for row in rows) for metric in metrics}
                for label, rows in samples.items()
            }
            print(f"{case} rows_per_side={load} fixture_bytes={fixture_bytes} {medians}", flush=True)
            report["cases"].append({
                "case": case, "rows_per_side": load, "fixture_bytes": fixture_bytes,
                "samples": samples, "medians": medians,
            })
    report["finished_at"] = datetime.now(timezone.utc).isoformat()
    options.report.parent.mkdir(parents=True, exist_ok=True)
    options.report.write_text(json.dumps(report, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--calibrate", action="store_true")
    parser.add_argument("--report", type=Path)
    parser.add_argument("--loads", default="1000,10000,50000")
    parser.add_argument("--format", choices=("json", "json-pretty"), default="json")
    parser.add_argument("--samples", type=int, default=5)
    parser.add_argument("--cases", default="jobs-dense,jobs-sparse,metrics")
    parser.add_argument("binaries", metavar="LABEL=PATH", nargs="*", type=lambda value: value.split("=", 1))
    options = parser.parse_args()
    options.cases = options.cases.split(",")
    try:
        options.loads = [int(load) for load in options.loads.split(",")]
    except ValueError:
        parser.error("--loads must contain comma-separated positive integers")
    if min(options.loads) < 1:
        parser.error("--loads must contain comma-separated positive integers")
    if not set(options.cases) <= {"jobs-dense", "jobs-sparse", "metrics"}:
        parser.error("--cases must contain jobs-dense, jobs-sparse or metrics")
    if any(len(pair) != 2 or not all(pair) for pair in options.binaries):
        parser.error("binaries must be LABEL=PATH")
    if len(dict(options.binaries)) != len(options.binaries):
        parser.error("binary labels must be unique")
    with tempfile.TemporaryDirectory(prefix="scout-diff-pressure-") as directory:
        temp = Path(directory)
        if options.calibrate:
            print(json.dumps(calibrate(temp / "stdout"), indent=2))
        elif options.report and options.binaries and options.samples >= 3:
            run(options, temp)
        else:
            parser.error("provide --report, at least one LABEL=PATH and at least three samples")


if __name__ == "__main__":
    main()
