# Changelog

All notable changes to this project are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project follows a pre-1.0 versioning policy: minor releases may include
breaking changes, and patch releases are for fixes.

## [Unreleased]

## [0.3.0] - 2026-12-07

### Added

- `--quiet` to suppress progress/status messages while keeping warnings and
  errors.
- `--diff` to print a unified diff of each rendered file to stdout. It implies
  `--dry-run`, so it never writes files or runs hooks.
- Shell completions for flags and scheme names, registered with
  `COMPLETE=<shell>` and kept current from the schemes directory.

### Changed

- **Breaking:** relative destinations now resolve against the directory
  containing the config file instead of the current working directory, matching
  relative templates. The same config therefore writes to the same place
  regardless of where `colourme` is invoked. `--dest-root` still overrides the
  base for relative destinations, and a relative `--dest-root` continues to
  resolve against the current working directory. Configs that relied on
  CWD-relative destinations should pass an explicit `--dest-root`.
- **Breaking:** config entries are now processed in declaration order instead
  of alphabetically. All entries are written before any `post_hook` runs, and
  hooks then run in declaration order, so a hook can rely on every destination
  from the same run. A write failure aborts remaining writes and runs no hooks;
  hook failures are still collected across all hooks and exit `1`. Dry-run and
  `--no-hooks` reports follow the same ordering. Existing configs need no
  changes.
- **Breaking:** stdout now carries only machine-readable data, starting with
  `--list` scheme names. Progress/status messages, warnings, and errors all go
  to stderr, so piped output is clean.
- Post-hook stdout is never inherited by the process. With `--verbose` it is
  relayed to stderr; otherwise it is discarded.

### Fixed

- Unknown fields in a config entry are rejected with an error naming the entry,
  the offending field, and the allowed fields. Typos such as `post_hoook` no
  longer silently skip the hook.

## [0.2.0] - 2026-12-01

### Added

- `--list` for listing schemes; `list` is now a normal scheme name.
- Close-match suggestions when a scheme is not found.
- `--verbose` to show post-hook stdout.
- A runnable `examples/basic/` project and README quickstart.
- GitHub Actions CI for formatting, clippy, tests, packaging, install smoke
  tests, MSRV, and Nix checks.
- Public documentation for configuration, the template language, the CLI,
  security, and architecture.
- MIT OR Apache-2.0 licensing and crates.io metadata.

### Changed

- `colourme` now depends on the published `colour_utils` crate instead of a
  sibling path checkout.
- Post-hook stdout is hidden by default.
- `--dest-root` no longer double-roots relative destinations when the root is
  under `$HOME`.
- Documentation is split into focused pages; the README is now a landing page.

### Fixed

- Empty template blocks such as `{{}}` return an error instead of panicking.
- Missing schemes report the requested path, schemes directory, and a
  `--list` hint.
- `Hex` display and parsing are consistent with the published `colour_utils`
  API.

## [0.1.0] - 2026-11-30

Initial development release: TOML schemes, `{{ ... }}` templates, colour
formats and operations, atomic writes, post-hooks, `--dry-run`, `--no-hooks`,
and `--dest-root`.
