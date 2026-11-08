# API pagination, compact traces, OpenAPI refresh

## Summary

Align `docs/openapi.yaml` and CLI with ScoutAPM public API notes: jobs and trace listings paginate with `limit`/`offset`, single-trace fetch accepts `compact=true` and `trace_type` for saved insights, and org `/usage` remains documented for `scout billing`.

## CLI

- `scout jobs`, `endpoint-traces`, `job-traces`, `anomaly-events`: `--limit`, `--offset`.
- `scout trace`: `--compact`, `--trace-type SavedRequest|SavedSlowJob`.

## Library

- `Client::list_jobs`, `list_endpoint_traces`, `list_job_traces`, `list_anomaly_events` accept pagination; `fetch_trace` accepts compact and trace type.
- `Client::anomaly_events_rows` for archive pull.
- `scout_lib::query_url` for tested query-string builders.

## Docs

- README API coverage list and examples updated.
- OpenAPI schemas: `PaginatedJobsListResponse`, list pagination metadata on trace and anomaly responses, `CompactTrace` and `TraceType` parameters.
