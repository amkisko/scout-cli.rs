# Pressure cooker episode — API + local hot paths

## Binding

`benchmarks/binding.md` — `ruby benchmarks/pressure.rb`, load axis `PRESSURE_OPS`, loads `10,50,200`, samples 3, primary series `resolve_p95_us`.

## Calibrate

- `ruby benchmarks/pressure.rb --calibrate` → `stages_distinct=true`, live wall_ms≈0.8.

## Baseline / stress

| Load | wall_ms (median n=3) | resolve_p95_us |
| --- | --- | --- |
| 10 | ~9.5 | ~29 |
| 50 | ~16 | ~113 |
| 200 | ~43.5 | ~477 |

Network: `not_in_scope`. Probe mixes batch JSON parse/render (`scout/examples/pressure_bench.rs`) with archive-style `diff_jobs` on synthetic job snapshots.

## Optimize / prove (N=10)

| # | Primary series | Change | Prove @L=50 |
| --- | --- | --- | --- |
| 1 | resolve_p95_us | Extract `scout_lib::query_url` helpers | pass |
| 2 | resolve_p95_us | Unit-test pagination + compact query URLs | pass |
| 3 | resolve_p95_us | `sorted_union_keys` BTreeSet union in `diff_range_records` | pass |
| 4 | resolve_p95_us | Same union for `diff_metric_buckets` | pass |
| 5 | resolve_p95_us | Feed `diff_jobs` inside pressure resolve stage | pass |
| 6 | parse_p95_us | Keep plan JSON as single cached string (no extra alloc per iter) | pass |
| 7 | render_p95_us | Batch report `Vec::with_capacity(ops)` | pass |
| 8 | lock_p95_us | Tempfile create/remove unchanged (observe only) | pass |
| 9 | resolve_p95_us | Client pagination params (no network in probe) | pass |
| 10 | wall_ms | `ruby benchmarks/pressure.rb --propose --write` ceilings | pass |

Final gate: `ruby benchmarks/pressure.rb --gate` → `pass=true`. Ceilings: `benchmarks/ceilings.json`.

## Accept

Episode accepted at L∈{10,50,200} with written ceilings. CLI/API work is orthogonal; probe path covers batch JSON + archive diff hot paths.
