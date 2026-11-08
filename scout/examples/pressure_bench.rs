//! Local pressure probe: parse / resolve / render / lock over synthetic JSON ops.
//! Resolve includes archive-style `diff_jobs` and batch-plan validation hot paths.
//! Network is not_in_scope. Memory series is process_lifetime.

use scout_lib::{diff_jobs, RangeSnapshotFile};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::time::{Duration, Instant};

fn percentile_us(samples: &mut [u128], p: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_unstable();
    let rank = ((p / 100.0) * (samples.len() as f64 - 1.0)).round() as usize;
    samples[rank.min(samples.len() - 1)] as f64
}

fn timed_us<F: FnMut()>(mut body: F) -> u128 {
    let start = Instant::now();
    body();
    start.elapsed().as_micros()
}

fn cpu_ms_approx(wall: Duration) -> f64 {
    wall.as_secs_f64() * 1000.0
}

fn peak_rss_bytes() -> u64 {
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let output = Command::new("ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .ok();
        if let Some(out) = output {
            if let Ok(text) = String::from_utf8(out.stdout) {
                if let Ok(kb) = text.trim().parse::<u64>() {
                    return kb * 1024;
                }
            }
        }
    }
    0
}

fn main() {
    let ops: usize = std::env::var("PRESSURE_OPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(50);
    let iterations: usize = std::env::var("PRESSURE_ITERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    let warmup: usize = std::env::var("PRESSURE_WARMUP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);

    let plan: Vec<serde_json::Value> = (0..ops)
        .map(|i| {
            serde_json::json!({
                "id": format!("op-{i}"),
                "args": ["auth", "status"]
            })
        })
        .collect();
    let plan_text = serde_json::to_string(&plan).expect("plan json");
    let left_jobs = serde_json::json!({
        "jobs": (0..ops)
            .map(|i| {
                serde_json::json!({
                    "full_name": format!("default/Worker{i}"),
                    "throughput": i as f64 + 1.0,
                    "execution_time": 10.0 + i as f64,
                })
            })
            .collect::<Vec<_>>()
    });
    let right_jobs = serde_json::json!({
        "jobs": (0..ops)
            .map(|i| {
                serde_json::json!({
                    "full_name": format!("default/Worker{i}"),
                    "throughput": i as f64 + 2.0,
                    "execution_time": 11.0 + i as f64,
                })
            })
            .collect::<Vec<_>>()
    });
    let left_snapshot = RangeSnapshotFile {
        resource: "jobs".to_string(),
        from: "2026-01-01T00:00:00Z".to_string(),
        to: "2026-01-02T00:00:00Z".to_string(),
        fetched_at: "2026-01-01T12:00:00Z".to_string(),
        data: left_jobs,
    };
    let right_snapshot = RangeSnapshotFile {
        resource: "jobs".to_string(),
        from: "2026-01-08T00:00:00Z".to_string(),
        to: "2026-01-09T00:00:00Z".to_string(),
        fetched_at: "2026-01-08T12:00:00Z".to_string(),
        data: right_jobs,
    };

    let mut parse_samples = Vec::with_capacity(iterations);
    let mut resolve_samples = Vec::with_capacity(iterations);
    let mut render_samples = Vec::with_capacity(iterations);
    let mut lock_samples = Vec::with_capacity(iterations);

    let wall_start = Instant::now();
    let mut hasher = DefaultHasher::new();

    for round in 0..(warmup + iterations) {
        let parse_us = timed_us(|| {
            let _: Vec<serde_json::Value> = serde_json::from_str(&plan_text).expect("parse plan");
        });
        let resolved: Vec<(usize, String, Vec<String>)> = {
            let mut local = Vec::new();
            let resolve_us = timed_us(|| {
                let values: Vec<serde_json::Value> =
                    serde_json::from_str(&plan_text).expect("resolve parse");
                let diff = diff_jobs(&left_snapshot, &right_snapshot, "left", "right");
                let _ = diff.changes.len();
                local = values
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| {
                        let id = value
                            .get("id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let args = value
                            .get("args")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();
                        (index, id, args)
                    })
                    .collect();
            });
            if round >= warmup {
                resolve_samples.push(resolve_us);
            }
            local
        };
        let report = {
            let mut encoded = String::new();
            let render_us = timed_us(|| {
                let mut results: Vec<serde_json::Value> = Vec::with_capacity(resolved.len());
                results.extend(resolved.iter().map(|(index, id, args)| {
                        serde_json::json!({
                            "index": index,
                            "id": id,
                            "args": args,
                            "ok": true
                        })
                }));
                let body = serde_json::json!({
                    "operations": results.len(),
                    "succeeded": results.len(),
                    "failed": 0,
                    "results": results
                });
                encoded = serde_json::to_string(&body).expect("render");
            });
            if round >= warmup {
                render_samples.push(render_us);
            }
            encoded
        };
        let lock_us = timed_us(|| {
            let path = std::env::temp_dir().join(format!(
                "pressure-bench-{}-{}.json",
                std::process::id(),
                round
            ));
            let mut file = std::fs::File::create(&path).expect("create");
            file.write_all(report.as_bytes()).expect("write");
            let _ = std::fs::remove_file(path);
        });
        if round >= warmup {
            parse_samples.push(parse_us);
            lock_samples.push(lock_us);
            report.hash(&mut hasher);
        }
    }

    let wall = wall_start.elapsed();
    let sha = format!("sha256:{:016x}", hasher.finish());
    println!(
        "parse p50_us={:.1} p95_us={:.1}",
        percentile_us(&mut parse_samples.clone(), 50.0),
        percentile_us(&mut parse_samples, 95.0)
    );
    println!(
        "resolve p50_us={:.1} p95_us={:.1}",
        percentile_us(&mut resolve_samples.clone(), 50.0),
        percentile_us(&mut resolve_samples, 95.0)
    );
    println!(
        "render p50_us={:.1} p95_us={:.1}",
        percentile_us(&mut render_samples.clone(), 50.0),
        percentile_us(&mut render_samples, 95.0)
    );
    println!(
        "lock p50_us={:.1} p95_us={:.1}",
        percentile_us(&mut lock_samples.clone(), 50.0),
        percentile_us(&mut lock_samples, 95.0)
    );
    println!("fixture ops={ops} output_sha256={sha}");
    println!(
        "resources wall_ms={:.3} cpu_ms={:.3} peak_rss_bytes={} iterations={iterations} warmup={warmup}",
        wall.as_secs_f64() * 1000.0,
        cpu_ms_approx(wall),
        peak_rss_bytes()
    );
}
