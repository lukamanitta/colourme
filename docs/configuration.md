# Configuration

A config is a TOML file whose top-level keys are entry names. Each entry
describes one template and destination.

```toml
[hypr]
template = "templates/hypr.lua"
destination = "~/.config/hypr/theme/colourme.lua"
post_hook = "hyprctl reload"

[ghostty]
template = "templates/ghostty"
destination = "~/.config/ghostty/themes/Luka"
```

| Field | Required | Meaning |
|---|---|---|
| `template` | yes | Template file to render |
| `destination` | yes | File to write |
| `post_hook` | no | Shell command to run after the file is written |

Unknown fields in an entry are rejected, so a typo such as `post_hoook` fails
instead of silently skipping the hook. A malformed config names the offending
entry and field, lists the allowed fields, and exits `1`.

## Entry order

Entries are processed in the order they are declared in the file, not
alphabetically. Declaration order controls:

- progress messages and `--diff` output;
- the order files are written; and
- the order `post_hook` commands run.

```toml
[zebra]   # processed first
# ...

[alpha]   # processed second, even though it sorts first
# ...
```

Existing configs need no changes; only the processing order differs from
previous releases, where entries were sorted by name.

## Path resolution

### Config path

`--config`, `COLOURME_CONFIG`, or the XDG default:

```text
$XDG_CONFIG_HOME/colourme/config.toml
```

### Template path

- A leading `~` expands to `$HOME`.
- An absolute path is used as-is.
- A relative path resolves against the directory containing the config file.

This means a config plus its `templates/` directory is portable between
`~/.config/colourme` and a Nix store path.

### Destination path

- A leading `~` expands to `$HOME`.
- An absolute path is used as-is.
- A relative path resolves against the directory containing the config file,
  matching how relative templates work. With `--dest-root` set, it resolves
  against the dest root instead.

A destination under `$HOME` is re-rooted under `--dest-root` when one is set.
A relative destination is resolved once against its base and is not re-rooted a
second time, even if the root is itself under `$HOME`.

Relative destinations used to resolve against the current working directory
unless `--dest-root` was set, so the same config could write to different
places depending on where it was invoked. They now always follow the config
file. To migrate, check configs with relative destinations: they now write
next to the config file (or under `--dest-root`) rather than under the
invocation directory. Adding `--dest-root` restores the old explicit behaviour.

Shell-style `$VAR` expansion is intentionally not performed. See
[docs/DECISIONS.md](DECISIONS.md) for the rationale.

## `--dest-root`

`--dest-root` is intended for hermetic renders, previews, and build systems:

```bash
colourme \
  --config ./config.toml \
  --schemes-dir ./schemes \
  --dest-root /tmp/theme-tree \
  Gruvbox
```

When set, `--dest-root` is the base for relative destinations and re-roots
destinations under `$HOME`. A relative `--dest-root` itself resolves against the
current working directory; that is the only case where the invocation directory
affects a destination.

Destinations outside `$HOME` are left unchanged. A config that targets such an
absolute path will fail at write time when rendered into a sandbox that does
not contain it.

## Writes and post-hooks

Every entry is rendered and written before any hook runs. Only once all writes
have succeeded does `colourme` run the `post_hook` commands, in declaration
order. A hook can therefore rely on every destination from the same run already
existing, regardless of where its own entry appears in the config.

A write error is fail-fast: the run stops immediately, remaining entries are
not written, and no hooks run at all.

Each hook is executed with:

```sh
sh -c '<resolved command>'
```

A failed hook does not stop later hooks from running. Hook resolution and
execution failures are collected, every remaining hook still runs, and the
process exits `1` with one aggregated summary at the end.

No hooks run under `--dry-run`, `--diff`, or `--no-hooks`. `--no-hooks` writes
every file first, then reports each skipped hook in declaration order.
`--dry-run` takes precedence and writes nothing.

Hook stdout is discarded unless `--verbose` is passed, in which case it is
relayed to stderr. It never reaches `colourme`'s stdout. Hook stderr remains
visible.

## Previewing changes

Use `--dry-run` to validate paths, templates, and hooks without writing files
or running hooks. Add `--diff` (or use it instead) to print a unified diff of
each rendered file to stdout:

```bash
colourme --diff Gruvbox
```

`--diff` implies `--dry-run`. An existing destination is diffed with `a/` and
`b/` paths; a missing destination is diffed from `/dev/null`, so a new file
appears as additions only. If an existing destination is not valid UTF-8,
`colourme` warns on stderr and shows the rendered content as a new file.

`--quiet` suppresses progress but never the diff. Dry-run reports follow the
same sequencing as a real run: every `would write` message (and every diff) is
printed in declaration order first, then all `would run post-hook` messages in
declaration order.

## Writes

Output is written atomically:

- the target's symlink chain is followed, so symlinks are written through;
- missing parent directories are created;
- content is written to a temporary file in the target directory;
- the temporary file is fsynced;
- the temporary file is renamed over the destination.

A crash or full disk therefore never leaves a partially written destination.
