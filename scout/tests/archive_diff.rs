use assert_cmd::Command;
use predicates::prelude::*;
use scout_lib::ArchiveLayout;
use std::path::PathBuf;

const DIFF_ARGS: [&str; 11] = [
    "diff",
    "jobs",
    "42",
    "--left-from",
    "2026-01-01T00:00:00Z",
    "--left-to",
    "2026-01-02T00:00:00Z",
    "--right-from",
    "2026-01-08T00:00:00Z",
    "--right-to",
    "2026-01-09T00:00:00Z",
];

struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("scout-diff-{name}-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn scout(&self) -> Command {
        let mut command = Command::cargo_bin("scout").unwrap();
        command
            .env("SCOUT_HOME", &self.0)
            .env("SCOUT_ARCHIVE_HOME", &self.0)
            .env_remove("SCOUT_APP_ID")
            .env_remove("SCOUT_APP");
        command
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn diff_distinguishes_invalid_snapshot_from_missing_snapshot() {
    let fixture = Fixture::new("invalid");
    let path = ArchiveLayout::new(&fixture.0).range_snapshot_path(
        42,
        "jobs",
        "2026-01-01T00:00:00Z",
        "2026-01-02T00:00:00Z",
    );
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, r#""not found""#).unwrap();

    fixture
        .scout()
        .args(DIFF_ARGS)
        .assert()
        .failure()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("invalid type"))
        .stderr(predicate::str::contains("archive pull").not());
}

#[test]
fn diff_reports_match_between_direct_json_and_batch() {
    use scout_lib::ArchiveStore;
    use serde_json::{json, Value};

    let fixture = Fixture::new("output");
    let mut store = ArchiveStore::open(ArchiveLayout::new(&fixture.0)).unwrap();
    for (from, to, data) in [
        (
            DIFF_ARGS[4],
            DIFF_ARGS[6],
            json!({"results": {"jobs": [
                {"full_name":"queue/Shared", "execution_time":1},
                {"full_name":"queue/Shared", "execution_time":5},
                {"full_name":"queue/Removed"}
            ]}}),
        ),
        (
            DIFF_ARGS[8],
            DIFF_ARGS[10],
            json!({"jobs": [
                {"name":"queue/Shared", "execution_time":8},
                {"name":"queue/Added"}
            ]}),
        ),
    ] {
        store
            .store_range_snapshot(42, "jobs", from, to, data, false)
            .unwrap();
    }

    let expected_changes = json!([
        {"key":"queue/Added","field":"jobs","left":null,"right":1.0,"delta":null,"status":"added"},
        {"key":"queue/Removed","field":"jobs","left":1.0,"right":null,"delta":null,"status":"removed"},
        {"key":"queue/Shared","field":"execution_time","left":5.0,"right":8.0,"delta":3.0,"status":"changed"}
    ]);
    let compact = fixture
        .scout()
        .args(DIFF_ARGS)
        .arg("--json")
        .assert()
        .success();
    let pretty = fixture
        .scout()
        .args(DIFF_ARGS)
        .arg("--json-pretty")
        .assert()
        .success();
    let batch = fixture
        .scout()
        .arg("batch")
        .write_stdin(json!([{"args": DIFF_ARGS}]).to_string())
        .assert()
        .success();
    let read = |result: &assert_cmd::assert::Assert| -> Value {
        serde_json::from_slice(&result.get_output().stdout).unwrap()
    };
    let report = read(&compact);
    assert_eq!(report["changes"], expected_changes);
    assert_eq!(read(&pretty), report);
    assert_eq!(read(&batch)["results"][0]["data"], report);
}
