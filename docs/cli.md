# CLI reference

## Usage

```text
colourme [OPTIONS] <scheme>
colourme [OPTIONS] --list
```

`<scheme>` is required unless `--list` is used. `--list` conflicts with a
scheme.

## Options

| Flag | Argument | Meaning |
|---|---|---|
| `--list` | — | List available schemes instead of rendering one |
| `--config` | `PATH` | Config TOML to use |
| `--schemes-dir` | `DIR` | Directory of `<scheme>.toml` files |
| `--dest-root` | `DIR` | Re-root `$HOME`-based destinations under `DIR`, and resolve relative destinations under `DIR` |
| `--no-hooks` | — | Write everything, then report skipped `post_hook` commands without running them |
| `--dry-run` | — | Resolve everything, run nothing, and write nothing; report in entry order |
| `--diff` | — | Print a unified diff to stdout; implies `--dry-run` |
| `--verbose` | — | Print the output of `post_hook` commands |
| `--quiet` | — | Suppress progress messages; warnings and errors still print |
| `-h`, `--help` | — | Print help and exit 0 |
| `-V`, `--version` | — | Print version and exit 0 |

## Entry order and hook timing

Config entries are processed in declaration order, not alphabetically. All
entries are written before any `post_hook` runs; hooks then run in declaration
order. A write error aborts the run before any hook starts. A failed hook does
not stop later hooks: failures are collected and the run exits `1` with one
summary. See [configuration.md](configuration.md#writes-and-post-hooks).

## Destination paths and `--dest-root`

Relative templates and relative destinations both resolve against the directory
containing the config file, so the same config writes to the same place
regardless of where `colourme` is invoked. When `--dest-root DIR` is set, a
relative destination resolves under `DIR` instead, which keeps hermetic
build-time renders reproducible. A relative `--dest-root` is itself resolved
against the current working directory; that is the only intentional use of the
invocation directory for destinations. See
[configuration.md](configuration.md#destination-path).

## Environment variables

Flags take precedence over environment variables:

| Variable | Equivalent |
|---|---|
| `COLOURME_CONFIG` | `--config` |
| `COLOURME_SCHEMES_DIR` | `--schemes-dir` |

Defaults:

```text
config:      $XDG_CONFIG_HOME/colourme/config.toml
schemes dir: $XDG_CONFIG_HOME/colourme/schemes
```

If `XDG_CONFIG_HOME` is unset or empty, `$HOME/.config` is used.

## Shell completions

Completions cover flags and scheme names. Scheme names are read from the
schemes directory at completion time, so the list stays current as schemes are
added or removed. An empty or partial scheme word completes scheme names only;
flags are offered once the current word starts with `-`.

The registration script calls back into `colourme`, so register it from your
shell config. Re-sourcing it after an upgrade keeps the script in step with the
binary, which sourcing from the shell config does automatically.

Bash (`~/.bashrc`):

```bash
source <(COMPLETE=bash colourme)
```

Zsh (`~/.zshrc`, after `compinit`):

```zsh
source <(COMPLETE=zsh colourme)
```

Fish (`~/.config/fish/completions/colourme.fish`):

```fish
COMPLETE=fish colourme | source
```

The schemes directory is resolved the same way as a normal run:
`--schemes-dir`, then `COLOURME_SCHEMES_DIR`, then the default. To disable
completions for a child process, set `COMPLETE=` or `COMPLETE=0`.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Success |
| `1` | Runtime error: I/O, parse, render, missing scheme, failed hook |
| `2` | Usage error: unknown flag, missing argument, conflicting arguments |

## Output streams

`colourme` keeps data and diagnostics on separate streams so output can be
piped reliably:

- **stdout** carries machine-readable data only. Today that is the scheme names
  printed by `--list`, one per line, and the unified diffs printed by `--diff`.
- **stderr** carries everything else: progress/status messages, warnings, and
  errors.
- Post-hook stdout never reaches `colourme`'s stdout. Without `--verbose` it is
  discarded; with `--verbose` it is relayed to stderr.
- Post-hook stderr is always inherited.
- `--quiet` suppresses progress/status messages only. Warnings and errors still
  print, and it does not conflict with `--verbose`. It does not suppress diff
  output, which is data on stdout.

## Examples

Live apply:

```bash
colourme Gruvbox
```

Preview without writing or running hooks. Reports list every `would write` in
declaration order, then every `would run post-hook`:

```bash
colourme --dry-run Gruvbox
```

Print a unified diff of the exact change `colourme` would make, without writing
or running hooks:

```bash
colourme --diff Gruvbox
```

`--diff` implies `--dry-run`, so it is safe to inspect live destinations. A
missing destination is diffed from `/dev/null`, so a new file appears as
additions only. If an existing destination is not valid UTF-8, `colourme` warns
on stderr and shows the rendered content as a new file instead. Diff text goes
to stdout; the `would write` summary stays on stderr. `--quiet` does not
suppress the diff.

List schemes:

```bash
colourme --list
```

Use an explicit config and scheme directory:

```bash
colourme \
  --config ~/.config/colourme/config.toml \
  --schemes-dir ~/.config/colourme/schemes \
  Gruvbox
```

Hermetic build-time render:

```bash
colourme \
  --config "$src/config.toml" \
  --schemes-dir "$src/schemes" \
  --dest-root "$out" \
  --no-hooks \
  Gruvbox
```

## Platform support

Linux and macOS are supported. Windows is not currently supported because
post-hooks use `sh -c` and output writes use Unix symlink semantics.

## Minimum Rust version

Building from source requires Rust **1.85** or newer.
