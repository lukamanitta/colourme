# Decisions log

Judgement calls made while building `colourme`, recorded with their context
and trade-offs.

## D1 — Use `clap` (derive) for the CLI

`clap` provides correct `--help`/`--version`/unknown-flag handling and exit-2
usage errors for free, plus flag/env precedence via the `env` attribute. It is
used with `features = ["derive", "env"]`.

## D2 — No `tempfile` dependency; temp name from pid + counter; fsync

Temporary files use `.colourme.<pid>.<counter>.tmp`. The process-local
`AtomicU64` counter plus the pid is collision-free for our single-threaded
writer and easier to test than a random name. The temp file is fsynced
(`File::sync_all`) before rename, which closes the "crash after rename leaves a
short file" window at negligible cost.

## D3 — `$VAR` expansion intentionally omitted

`~` is expanded, but `${VAR}`/`$VAR` are deliberately not. The Nix goal is a
*portable* config, and ambient-env expansion would make rendering depend on the
caller's environment and could corrupt paths containing `$`. The portable case
is served by relative paths: templates relative to the config file, and
destinations relative to the config file or `--dest-root`. Easy to revisit if a
concrete need appears.

## D4 — Listing is `--list`, not a positional keyword

Listing is an explicit flag: `colourme [OPTIONS] --list`. The scheme
positional is optional only when `--list` is present, and `--list` conflicts
with a scheme. This keeps a single parser shape, lets listing compose with the
other flags, and frees `list` as a valid scheme name. It replaces the earlier
positional `list` keyword.

## D5 — Aggregate hook failures, keep going, exit 1

Rather than abort at the first failing hook (which would leave later entries
unwritten and unordered relative to a reload), we still run every entry, collect
each failure, and return one aggregated error so the process exits 1. None of
the hooks run under `--dry-run` or `--no-hooks`.

## D6 — Warn only for blocks with no `||` fallback

A missing key that is masked by a fallback is an explicit authoring choice
(e.g. Catppuccin lacking `accent_alt_1`), so warning there would be noise. We
warn only when a `{{ ... }}` block has a single expression that references an
absent scheme path, deduplicated per entry. This surfaces a genuinely missing
key before the render-time error without changing fallback behaviour. The scan
is best-effort: unparseable templates are left for the renderer to report.

## D7 — Cache resolved blocks by exact literal text

Resolved expressions are cached by their exact literal text across the run,
which is what makes `random_select` repeatable. Whitespace/argument changes
produce a different key and therefore an independent draw. We kept this rule
and documented it in `main.rs` rather than re-keying on the resolved
expression, which would not change repeatability and would add complexity.

## D8 — Multiple templates per entry deferred to GitHub issue #31

This is a config-schema change beyond the Nix seam. It is not addressed
here, to keep the config schema backwards compatible; it is tracked in
GitHub issue #31.

## D9 — `invert_brightness` fixed in `colour_utils`

Registering `invert_brightness` exposed a latent bug: HSV value spans
0–100 but the operation computed `1.0 - v`, producing out-of-range values.
Fixed there (`2a48fce`) with tests for `invert` and `invert_brightness`
and committed separately.

## D10 — Config stores raw paths; resolution lives in `paths`

`Config` no longer expands `~`; it stores the declared strings. All
resolution (tilde, XDG, relative-to-config, `--dest-root` re-rooting) is
centralised in the pure, unit-tested `paths` module. This is what makes
the portable-config behaviour testable without touching the environment.

## D11 — `--dest-root` applies only to `$HOME`-based destinations

Destinations outside `$HOME` are left untouched (rather than erroring).
Re-rooting uses `Path::strip_prefix`, so `~` alone maps to the root and `~/x`
maps to `root/x`. Relative roots resolve against the CWD at CLI-parse time.
Relative destinations resolve once against `--dest-root` and are not re-rooted
a second time, even when the root itself is under `$HOME`.

## D12 — `colour_utils` is consumed from crates.io

`colour_utils` 0.1.0 is published on crates.io, so `colourme` depends on
`colour_utils = "0.1"` instead of the sibling path. This makes a clean clone
build and install without a second checkout, and removes the synthetic
sibling-tree assembly from `flake.nix`. Local co-development uses a temporary
`[patch.crates-io]` entry, documented in the README.

## D13 — Completions are dynamic and activated by `COMPLETE`, not a flag

Completions must include scheme names, which come from a runtime schemes
directory and cannot be baked into a generated script. We use
`clap_complete`'s dynamic engine (`unstable-dynamic`): `CompleteEnv` writes the
shell registration on demand, and an `ArgValueCompleter` reads the schemes
directory for the positional. This also keeps the clap definition as the single
source of truth for flags, and lets the completion read `--schemes-dir` from
the in-progress command line. Flags are hidden from the candidate set unless
the current word starts with `-`, so Tab on an empty word lists schemes first.

A `completions` subcommand was rejected for the same reason as D4: `completions`
must remain a valid scheme name. A `--completions` flag built on
`clap_complete`'s static generator was rejected because it can only complete
flags, not runtime scheme names. Using the unstable engine is a pre-1.0
trade-off; bump `clap_complete` deliberately and re-source completions after
upgrades.

## D14 — stdout is data, stderr is status; hook stdout is never inherited

stdout is reserved for machine-readable output, starting with `--list` scheme
names; all progress/status messages, warnings, and errors go to stderr. This
keeps `colourme --list` (and future rendered content/diffs) safe to pipe. The
`--quiet` flag gates progress/status messages only, so warnings and errors stay
visible. Post-hook commands never inherit `colourme`'s stdout: without
`--verbose` their stdout is discarded, and with it their stdout is copied to
stderr. Hook stderr remains inherited so failures are never hidden. Moving
progress off stdout is a breaking change for callers that scraped it, accepted
pre-1.0 in exchange for a stable pipeline contract.

## D15 — `--diff` prints unified diffs on stdout and implies `--dry-run`

`--diff` is the inspection mode: it prints a unified diff per entry to stdout
while the existing concise `would write` summary stays on stderr. It is
implemented with `similar` rather than hand-rolled diffing. Because the point is
to inspect a change before it happens, `--diff` implies `--dry-run`: it never
writes files or runs post-hooks, even without the explicit flag. This keeps the
safe behaviour impossible to forget and preserves the #16 stream contract.

Existing destinations are diffed from their current UTF-8 contents using `a/`
and `b/` headers. A missing destination is diffed from `/dev/null` and therefore
shows additions only, making a new file obvious. If an existing destination
cannot be read as UTF-8 (or cannot be read at all), colourme warns on stderr and
falls back to the same `/dev/null` representation instead of failing or
panicking; it still never writes. `--quiet` suppresses progress but not the diff
because the diff is stdout data. Multiple entries print in processing order.

A `--stdout` mode was rejected in favour of `--diff`: emitting raw rendered
content would not show how it differs from what is currently on disk, and piping
several entries together would be ambiguous.

## D16 — Declaration order is preserved; all writes precede all hooks

The `toml` crate is built with `preserve_order`, so `toml::Table` keeps the
order keys appear in the file. Entries are processed in that order rather than
alphabetically: progress messages, writes, diffs, and hooks all follow the
author's declaration order. Configs need no changes; the ordering guarantee is
new, and changing from sorted to declaration order is an accepted pre-1.0
breaking change.

Writes and hooks are sequenced in separate phases. Every entry is rendered and
written first, then hooks run in declaration order. Previously `render_entry`
ran a hook immediately after writing its own entry, so a hook could observe the
filesystem before later entries existed. A reload hook commonly needs the whole
theme tree in place, so deferring hooks makes that pattern reliable. The
rendering cache is still shared across both phases, so expressions resolved in
templates are reused by hooks rather than drawn again.

Failure behaviour is intentionally asymmetric. A write error is fail-fast: later
entries are not written and no hooks run, because running hooks against a
half-written tree is worse than stopping. A hook failure is aggregated instead: every remaining hook still runs, failures
(including hook expression resolution errors) are collected, and one summary is
returned so the process exits `1`. This preserves D5 while moving the phase
boundary.

Dry-run and `--no-hooks` keep their existing no-write/no-execute contracts but
report in the new sequence: all `would write` messages (and diffs) in
declaration order, then all `would run post-hook` or skipped-hook messages in
declaration order.

## D17 — Relative destinations resolve against the config directory

A relative template already resolved against the directory containing the
config file, but a relative destination resolved against the process CWD unless
`--dest-root` was set. The same config could therefore write to different
places depending on where `colourme` was invoked, which is a footgun for
dotfiles and for service or keybinding launches that have an unpredictable
working directory.

Relative destinations now resolve against the config directory too, so a
config and its output tree move together. `--dest-root` still overrides that
base: when it is set, a relative destination resolves under the root, preserving
the hermetic build/preview behaviour from D11. `~` and absolute destinations
keep their previous semantics, including `$HOME` re-rooting under
`--dest-root`. A relative `--dest-root` itself continues to resolve against the
CWD at CLI-parse time (D11); this is the only intentional CWD dependence for
destinations and is documented as such.

Rejecting relative destinations, or requiring `--dest-root` for them, was
considered and rejected: it would break the portable config-plus-templates
layout that D3 and D10 aim for. Making the destination base follow the config
file is the smallest rule that makes relative paths predictable without a new
flag.

This is a deliberate pre-1.0 breaking change. Configs that relied on
CWD-relative destinations now write next to the config file; passing an
explicit `--dest-root` restores the old behaviour. Template resolution,
`--dest-root` parsing, hook ordering, output streams, and diff behaviour are
unchanged.

