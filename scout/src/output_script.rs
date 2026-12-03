use super::as_short_str;
use serde_json::Value;

/// True when a paginated Scout results object reports more pages.
pub fn has_more_truncated(value: &Value) -> bool {
    value
        .as_object()
        .and_then(|map| map.get("has_more"))
        .and_then(Value::as_bool)
        == Some(true)
}

/// Warn on stderr when the API page was truncated (`has_more=true`).
pub fn warn_if_has_more(value: &Value, quiet: bool) {
    if quiet || !has_more_truncated(value) {
        return;
    }
    eprintln!("More results available (has_more=true). Pass --limit / --offset to page.");
}

const SCRIPT_LIST_KEYS: [&str; 8] = [
    "traces",
    "jobs",
    "anomaly_events",
    "endpoints",
    "apps",
    "insights",
    "errors",
    "error_groups",
];

fn script_plain_list_rows(value: &Value) -> Option<&[Value]> {
    let map = value.as_object()?;
    for key in SCRIPT_LIST_KEYS {
        let Some(Value::Array(items)) = map.get(key) else {
            continue;
        };
        if !items.is_empty() && items.iter().all(Value::is_object) {
            return Some(items.as_slice());
        }
    }
    None
}

pub fn format_script_plain(value: &Value) -> String {
    if let Some(items) = script_plain_list_rows(value) {
        return items
            .iter()
            .map(format_script_record)
            .collect::<Vec<_>>()
            .join("\n");
    }
    match value {
        Value::Array(items) if items.iter().all(Value::is_object) => items
            .iter()
            .map(format_script_record)
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(_) => format_script_record(value),
        other => other.to_string(),
    }
}

fn format_script_record(value: &Value) -> String {
    let Some(map) = value.as_object() else {
        return value.to_string();
    };
    map.iter()
        .map(|(key, nested)| {
            let rendered = as_short_str(nested).unwrap_or_else(|| nested.to_string());
            format!("{key}={rendered}")
        })
        .collect::<Vec<_>>()
        .join("\t")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_script_plain_one_record_per_line() {
        let value = serde_json::json!([
            {"id": 1, "name": "a"},
            {"id": 2, "name": "b"}
        ]);
        let output = format_script_plain(&value);
        assert_eq!(output.lines().count(), 2);
        assert!(output.contains("id=1"));
        assert!(output.contains("name=b"));
    }

    #[test]
    fn format_script_plain_unwraps_paginated_traces() {
        let value = serde_json::json!({
            "traces": [
                {"id": 10, "uri": "/a"},
                {"id": 11, "uri": "/b"}
            ],
            "count": 2,
            "total_count": 5,
            "has_more": true
        });
        let output = format_script_plain(&value);
        assert_eq!(output.lines().count(), 2);
        assert!(output.contains("id=10"));
        assert!(output.contains("uri=/b"));
        assert!(!output.contains("has_more="));
        assert!(!output.contains("total_count="));
    }

    #[test]
    fn has_more_truncated_reads_flag() {
        assert!(has_more_truncated(
            &serde_json::json!({"has_more": true, "traces": []})
        ));
        assert!(!has_more_truncated(&serde_json::json!({"has_more": false})));
        assert!(!has_more_truncated(&serde_json::json!([{"id": 1}])));
        assert!(!has_more_truncated(&serde_json::json!({})));
    }
}
