# Archive diff pressure and delivery audit

## Participants

Andrei Makarov (@amkisko)

## Decisions

Keep Rustls with AWS-LC for distribution. The experiment exercised the two
alternate backends through list and trace requests. The local certificate
fixture and one platform bound the conclusions about system trust and TLS.
TLS choices used the same locked Reqwest version, 0.13.5.

Make `tui` and `cli-docs` opt-in under RFC 0008. Homebrew and AUR opt into
`cli-docs` because they invoke the generators during packaging. The Cargo
default build requires a subcommand and reports usage exit code 2.

Gate default release `scout` at 5,767,168 file bytes (5.5 MiB) in the Ubuntu
x64 and macOS arm64 CI jobs. Propose 5,242,880 bytes (5.0 MiB) for the arm64
macOS slim build after collecting comparable CI samples. It leaves 273,296
bytes above the local 4,969,584-byte sample.

## Effects

### Archive diff

On arm64 macOS 27.2.1, Rust 1.99.1, base revision `b40ed85` with the current
OpenAPI and pagination work present in both builds. `archive_diff.py` used
1,000, 10,000, and 50,000 rows or points per side. It ran one warmup, rotated
binary order, and recorded five independent samples per case. The meter
separated idle elapsed time (107.3 ms wall and 17.0 ms CPU) from the busy
child (102.1 ms wall and 98.6 ms CPU). The busy fixture increased peak RSS
from 13,467,648 to 47,120,384 bytes and verified the stdout digest.

The largest dense job fixture occupied 14,433,724 input bytes and emitted
11,555,829 compact JSON bytes. The base and final release builds produced
identical output digests at each load, including the pretty JSON run.
Medians at 50,000 rows or points per side follow in wall ms, CPU ms, and
process peak RSS MiB.

- Dense jobs went from 275.0 / 266.3 / 458.2 to 136.4 / 128.5 / 188.2.
- Sparse jobs went from 224.3 / 217.7 / 414.1 to 105.6 / 101.3 / 175.3.
- Metrics went from 15.2 / 12.0 / 25.1 to 14.4 / 11.7 / 24.6.
- Pretty JSON dense jobs went from 303.0 / 295.3 / 463.8 to 146.5 / 141.3 / 188.2.

The diff path previously cloned each range row during extraction and again
during indexing. It now borrows rows and names and builds one ordered index
for both sides. A duplicate key still resolves to its last record on each
side. The direct compact and pretty JSON commands serialize the report
through a buffered writer. Batch and script output retain their existing
contracts. The archive files and manifest are the disk inputs. The diff
creates its report in process memory and performs no ScoutAPM requests.
The command still holds both parsed snapshots and the change list in memory.
The episode measured file sizes and process resources. Energy was not measured.

A corrupt snapshot containing the string `"not found"` previously produced
the missing-snapshot pull hint. The new integration test first failed on
that hint and passed once the loader classified the underlying read error.
The positive missing-snapshot test still passes. The output regression test
also checks added, removed, and changed rows through direct JSON and batch.
Existing pagination and TSV logic moved together into `output_script.rs` to
resolve the output module's line-budget failure.

### Iterations at 50,000 rows or points per side

Each experiment passed the report digest check. The comparison base used
288.2 ms CPU and 455.2 MiB peak RSS for dense jobs. Measurements below are
five-sample medians. CPU values apply to dense jobs unless indicated.

1. Peak RSS. Borrow archive rows to avoid deep clones. 285.8 MiB. Kept.
2. CPU. Use one ordered index to remove union construction and lookups.
   164.8 ms versus 185.6 ms with borrowed rows. Kept.
3. Peak RSS. Borrow row names to reduce allocation. 215.5 MiB versus
   277.5 MiB with the unified index and allocated keys. Kept.
4. CPU. Try a hash index and final sort. 157.2 ms dense and 92.3 ms sparse.
   The single ordered index retained the simpler ordering path.
5. CPU. Try a borrowed key union with separate indexes. 182.6 ms.
   Retained the unified index.
6. Metrics RSS. Accumulate sum and count directly. 24.9 MiB versus 25.0 MiB
   with the vector. The difference was within the observed variation.
7. Metrics CPU. Borrow metric keys. 11.1 ms versus 11.0 ms with the accumulator
   alone. Retained the existing metrics algorithm.
8. Peak RSS. Stream the typed JSON report. 188.6 MiB versus 217.1 MiB with
   the same index and value conversion. Kept.
9. CPU. Serialize directly into one string. 129.5 ms versus 135.2 ms for
   streaming, with 200.2 MiB peak RSS versus 188.6 MiB. Chose streaming.
10. CPU. Read JSON as bytes. 139.2 ms versus 135.2 ms for string input.
    Retained string input.

Local prove ceilings at 50,000 were the selected streaming experiment's
median times 1.15. Dense jobs passed 164 ms wall, 156 ms CPU, and 227,455,796
bytes RSS. Sparse jobs passed 121 ms, 116 ms, and 211,892,634 bytes. Metrics
passed 16 ms, 13 ms, and 30,014,669 bytes. These limits apply to the observed
host; the delivery budget uses binary file bytes.

### TLS variants and artifact size

The first TLS matrix used the same full CLI source for all backends. Cold
builds used isolated copies and target directories with six Cargo jobs.
File bytes come from the release executable. Build timings come from
`/usr/bin/time -p`. The two HTTPS commands negotiated against a loopback
fixture with an ephemeral CA and a stand-in for the 1Password executable.
Both commands returned the expected payload with the trusted CA and refused
both an untrusted CA and a hostname mismatch. The list used the `ls` alias
and the trace used `--compact`.

- AWS-LC built in 39.33 s, occupied 5,631,744 bytes, and negotiated TLS 1.3.
- ring built in 22.40 s, occupied 4,172,208 bytes, and negotiated TLS 1.3.
- native-tls built in 20.02 s, occupied 3,213,216 bytes, and negotiated TLS 1.2.

The 50,000-row dense archive diff A/B medians were 270.6 / 261.3 / 455.6 for
AWS-LC, 286.6 / 278.6 / 504.1 for ring, and 285.8 / 276.6 / 513.0 for
native-tls, in wall ms, CPU ms, and RSS MiB. All outputs were byte-identical.
The archive command itself takes the synchronous local path before HTTP
client creation, so the variant results measure process differences without
exercising TLS. The smoke run covers TLS interoperability on this host.
A local advisory scan on each lockfile for macOS arm64 returned zero matches
from the advisory database at revision `685d32f` (2026-07-31). The scan did
not fetch a newer database or check yanked packages.

The final slim matrix repeated the TLS outcomes and archive output digests.
AWS-LC, ring, and native-tls measured 4,969,584, 3,543,184, and 2,550,768
file bytes. The cold builds took 30.56, 15.75, and 14.96 seconds, with
282,054,656, 246,009,856, and 224,288,768 bytes in their build directories.
Dense diff wall medians were 119.5, 119.9, and 120.3 ms. CPU and peak RSS
were likewise within 1% in that case.

After the feature gates and diff changes, the AWS-LC builds occupied
4,969,584 bytes with default features, 5,138,208 with `cli-docs`, 5,496,608
with `tui`, and 5,648,512 with both. The default dependency tree excluded
Ratatui, Crossterm, clap_complete, and clap_mangen. The local delivery check
logged 8.829 seconds for an incremental release build. It accepted a file
at the inclusive ceiling and rejected one byte above the ceiling.

### Validation

- `cargo test --offline --locked --workspace` passed including the default feature and archive regressions.
- `cargo test --offline --locked --workspace --features scoutapm-cli/tui,scoutapm-cli/cli-docs` passed both optional CLI features.
- `cargo test --locked --workspace --all-features` passed in an isolated Cargo cache after fetching the locked Parquet dependencies.
- `cargo clippy --offline --locked --workspace --all-targets -- -D warnings` passed. The same check with the two CLI features and with `--all-features` in the isolated cache also passed.
- `cargo fmt --all -- --check`, `cargo run --offline --locked -p release --bin check-loc`, and `cargo run --offline --locked -p release --bin sync-packaging -- --check` passed.
- `CARGO_NET_OFFLINE=true make delivery-budget` passed on macOS arm64.
- `CARGO_NET_OFFLINE=true make pressure-bench` returned success. The legacy
  probe reported zero RSS and used wall time as a CPU proxy. Resource claims
  in this review come from the calibrated archive probe.

## Next

Collect the first hosted Ubuntu and macOS samples before tightening the size
ceiling. A decision to switch TLS should include the Linux backend and
trust-store path. The current smoke covers the local endpoint and simulated
credentials. The current resource data covers local archive operations.

## Source

- [Pressure commands and fixtures](../../benchmarks/binding.md)
- [Previous binary size audit](20261108070000_binary-size-deps.md)
- [RFC 0008](../../rfcs/0008-slim-cli-features.md)
- [Reqwest TLS backend configuration](https://docs.rs/reqwest/0.13.5/reqwest/tls/)
- [GitHub-hosted runner architectures](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)

Raw local results are in `benchmarks/output` under `archive-diff-calibration.json`,
`tls-archive-diff.json`, `archive-diff-experiments.json`, `archive-diff-final.json`,
`archive-diff-pretty.json`, and the final A/B reports in `tls-slim/`.
