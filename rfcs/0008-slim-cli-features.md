# RFC 0008: Slim CLI features

- Type: Standards Track
- Status: Stable
- Created: 2026-12-02
- Author: Scout CLI contributors
- Relates: RFC 0005

## Summary

Make the terminal browser and documentation generators independent Cargo
features so the default Scout CLI can ship a smaller command-line binary.

## Motivation

Scripts and automation use data commands and local archive operations. The
terminal browser and generators increase the installed binary size for every
Cargo installation.

## Guide-level explanation

Install the default CLI with `cargo install scoutapm-cli`. Use
`cargo install scoutapm-cli --features tui,cli-docs` for the terminal browser,
shell completions, and manual page generators.

## Reference-level explanation

The default build requires a subcommand and reports a usage error with exit
code 2 if none is supplied. The `tui` feature enables the no-subcommand browser
and its `--app`, `--tab`, `--refresh`, and `--utc` options. Its terminal and
`--no-input` checks follow RFC 0005.

The `cli-docs` feature enables `scout completions` and `scout man`. A package
recipe may enable it to install shell completions and the manual page. Each
feature can be used independently. Query, batch, and archive commands are
available in each build. Parquet export keeps its existing feature.

## Drawbacks

Users of the browser and documentation generators must select features when
installing with Cargo. Package recipes that generate documentation must enable
`cli-docs` before invoking those commands.

## Rationale and alternatives

Independent features let users add the browser or generators to an otherwise
default build. A single full-build feature would bind tools with different
users and runtime dependencies.

## Unresolved questions

Confirm tighter binary size limits on each supported release runner from
release builds with the default features.
