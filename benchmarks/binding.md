# Pressure benchmarking binding

- measure command: `PRESSURE_LOADS=10,50,200 PRESSURE_SAMPLES=3 ruby benchmarks/pressure.rb`
- self-test / calibrate command: `ruby benchmarks/pressure.rb --calibrate`
- ceilings file: `benchmarks/ceilings.json`
- load axis: synthetic batch operation count (`PRESSURE_OPS` / `PRESSURE_LOADS`; L1 ladder 10/50/200)
- samples-per-load default: 3 (`PRESSURE_SAMPLES`)
- min episode iterations: 10
- propose-basis: `max` × headroom 1.15 for timing series; `median` × headroom for `peak_rss_bytes`
- Memory probe class: `process_lifetime`
- network: `not_in_scope` (local fixtures only)
- primary series default: `resolve_p95_us`
- gate / propose / write: same env as measure, plus `--gate` / `--propose` / `--propose --write`
- package example: `scout/examples/pressure_bench.rs` (`cargo build -p scoutapm-cli --example pressure_bench --release`)

## Archive diff pressure

`archive_diff.py` runs the release `scout diff` command with local job snapshots
and metric buckets. It needs Python 3.11 or later on macOS or Linux. Calibrate,
then measure one or more binaries. The harness rotates the binary order, runs
one warmup and five samples per load, checks the expected change count, and
requires identical SHA-256 output across all samples. Use `--format json-pretty`
to exercise indented output.

```sh
python3 benchmarks/archive_diff.py --calibrate
python3 benchmarks/archive_diff.py --report benchmarks/output/archive-diff.json \
  base=path/to/base/scout candidate=target/release/scout
```

The load axis is rows or metric points per side, with 1,000, 10,000, and 50,000
as the default ladder. Elapsed time is monotonic wall time, CPU is child user
plus system time, and memory is process-lifetime peak RSS from `wait4`.
Storage is fixture, stdout, and binary file bytes. Network is `not_in_scope`.
The audit records a local proposal at median times 1.15 for wall, CPU, and RSS.
Use three or more independent samples per load. A pressure episode uses at
least ten candidate measurements before acceptance.

## TLS backend comparison

Run the variant builder with a fresh output directory. It copies the
workspace, resolves the alternate TLS features, and makes separate
release and smoke binaries. The smoke builds trust a single ephemeral CA
through a fixture-only source edit in each copy. Add `--offline` to use only
the dependencies in the local Cargo registry cache. The smoke requires
the OpenSSL command-line tool and permission to bind a loopback port.

```sh
matrix=benchmarks/output/tls-comparison
python3 benchmarks/tls_variants.py --features '' "$matrix"
python3 benchmarks/tls_smoke.py \
  aws-lc="$matrix/aws-lc-smoke" ring="$matrix/ring-smoke" native-tls="$matrix/native-tls-smoke"
python3 benchmarks/archive_diff.py --report "$matrix/archive-diff.json" \
  aws-lc="$matrix/aws-lc-scout" ring="$matrix/ring-scout" native-tls="$matrix/native-tls-scout"
```

Omit `--features ''` to compare builds with both `tui` and `cli-docs`. Build
seconds, binary bytes, and dependency build directory bytes are in
`builds.json`. `make delivery-budget` checks the default release binary file
size in CI and logs build time as a separate sample.
