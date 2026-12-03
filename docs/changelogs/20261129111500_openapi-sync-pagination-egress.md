# OpenAPI sync and pagination egress

## Participants

Andrei Makarov (@amkisko)

## Decisions

Refresh `docs/openapi.yaml` from the live Scout export at `https://scoutapm.com/api/v0/openapi.yaml`, then keep house annotations for org `/usage` (`scout billing`) and undocumented `trace_type` on single-trace fetch.

When a list payload reports `has_more=true`, print a stderr hint to page with `--limit` / `--offset` unless `--quiet`.

For `--plain` / script-plain, unwrap known list keys (`traces`, `jobs`, `anomaly_events`, and siblings) so each row is one TSV record instead of one wrapper line.

## Effects

Bundled OpenAPI gains live schemas (`PaginationMeta`, `TraceSpan`, `CompactTraceSpan`, enriched `TraceDetail`) plus the two house annotations. Script consumers of paginated list commands get row-oriented TSV. Operators see truncation when the API page is incomplete.

## Next

CI drift check against the live OpenAPI URL. Optional wiremock contract tests for dual-shape list responses. Optional `--all` auto-page with a bound.

## Source

- Live export: https://scoutapm.com/api/v0/openapi.yaml
- Upstream notes: https://scoutapm.com/docs/api
- Plan: OpenAPI egress patch (audit follow-up)
- Code: `scout/src/output.rs`, `scout/src/commands.rs`, `docs/openapi.yaml`
