//! Query-string helpers for ScoutAPM API URLs (unit-tested without HTTP).

use std::collections::BTreeSet;

/// Append `limit` and `offset` when present.
pub fn push_pagination(params: &mut Vec<String>, limit: Option<u32>, offset: Option<u32>) {
    if let Some(limit) = limit {
        params.push(format!("limit={limit}"));
    }
    if let Some(offset) = offset {
        params.push(format!("offset={offset}"));
    }
}

/// Append a boolean flag when true (`compact=true`).
pub fn push_bool(params: &mut Vec<String>, key: &str, value: bool) {
    if value {
        params.push(format!("{key}=true"));
    }
}

/// Append `key=value` when the value is present.
pub fn push_optional(params: &mut Vec<String>, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        params.push(format!("{key}={}", urlencoding::encode(value)));
    }
}

/// Join base path and query parameters.
pub fn with_query(mut path: String, params: &[String]) -> String {
    if params.is_empty() {
        return path;
    }
    path.push('?');
    path.push_str(&params.join("&"));
    path
}

/// Union of keys from two maps sorted for stable diff iteration.
pub fn sorted_union_keys(
    left: impl IntoIterator<Item = String>,
    right: impl IntoIterator<Item = String>,
) -> Vec<String> {
    let mut keys: BTreeSet<String> = left.into_iter().collect();
    keys.extend(right);
    keys.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagination_query() {
        let mut params = vec!["from=1".to_string()];
        push_pagination(&mut params, Some(20), Some(40));
        let url = with_query("/apps/1/jobs".to_string(), &params);
        assert!(url.contains("limit=20"));
        assert!(url.contains("offset=40"));
        assert!(url.contains("from=1"));
    }

    #[test]
    fn compact_trace_query() {
        let mut params = Vec::new();
        push_bool(&mut params, "compact", true);
        let url = with_query("/apps/1/traces/9".to_string(), &params);
        assert_eq!(url, "/apps/1/traces/9?compact=true");
    }

    #[test]
    fn sorted_union_keys_dedupes() {
        let left = ["a".to_string(), "b".to_string()];
        let right = ["b".to_string(), "c".to_string()];
        assert_eq!(sorted_union_keys(left, right), vec!["a", "b", "c"]);
    }
}
