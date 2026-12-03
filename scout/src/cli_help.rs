pub const LONG_ABOUT: &str = "\
Query ScoutAPM apps, endpoints, traces, metrics, and errors from the terminal.

Examples:
  scout apps
  scout endpoints 123 --range 1day
  scout endpoints my-app --range 1day --web
  scout metric 123 response_time --range 7days
  scout parse-url \"https://scoutapm.com/apps/123\"
  scout setup
  echo '[{\"args\":[\"archive\",\"path\"]}]' | scout batch

Documentation: https://github.com/amkisko/scout-cli.rs
API reference: https://github.com/amkisko/scout-cli.rs/blob/main/docs/openapi.yaml
Report issues: https://github.com/amkisko/scout-cli.rs/issues";

pub const AFTER_HELP: &str = "\
Output:
  -o plain          Human-readable tables (default)
  --plain           Script-stable tab-separated records
  -o json           Pretty JSON (backward compatible)
  --json            Compact JSON for scripts

App targeting:
  APP               Numeric id or exact app name (optional when --app-id / SCOUT_APP / SCOUT_APP_ID is set)
  --app-id / SCOUT_APP_ID / app.id
  SCOUT_APP / app.name

Batch (`scout batch`): stdout is always a JSON report; use --json-pretty for indented output.

Exit codes: 0 success, 1 general error, 2 usage, 3 auth, 4 API, 5 I/O

Run `scout help <command>` for command-specific examples.";

pub(super) fn after_help() -> String {
    if cfg!(feature = "tui") {
        format!("{AFTER_HELP}\n\nInteractive TUI (no subcommand): --app, --tab, --refresh, --utc")
    } else {
        AFTER_HELP.to_string()
    }
}
