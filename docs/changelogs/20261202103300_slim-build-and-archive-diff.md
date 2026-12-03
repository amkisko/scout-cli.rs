# Slim build and archive diff

## Participants

Andrei Makarov (@amkisko)

## Decisions

Make the terminal browser and documentation generators opt-in under RFC 0008.
Keep the documentation generators enabled in recipes that install their output.

## Effects

The default `scout` build requires a subcommand. Install with
`--features tui,cli-docs` for the terminal browser, shell completions, and the
manual page. Large archive diffs use less memory and CPU in the local probe.
The missing-snapshot hint now follows the actual file read failure.

## Source

- [RFC 0008](../../rfcs/0008-slim-cli-features.md)
- [Archive diff pressure and delivery audit](../reviews/20261202103300_archive-diff-pressure-and-delivery.md)
