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
| `--dest-root` | `DIR` | Re-root `$HOME`-based destinations under `DIR` |
| `--no-hooks` | — | Render and write, but run no `post_hook` commands |
| `--dry-run` | — | Resolve everything, run nothing, and write nothing |
| `--verbose` | — | Print the output of `post_hook` commands |
| `-h`, `--help` | — | Print help and exit 0 |
| `-V`, `--version` | — | Print version and exit 0 |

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

- Progress messages currently go to stdout.
- Warnings and errors go to stderr.
- Post-hook stdout is discarded unless `--verbose` is set.
- Post-hook stderr is always inherited.

A stricter stdout/stderr contract and `--quiet` are planned in issue #16.

## Examples

Live apply:

```bash
colourme Gruvbox
```

Preview without writing or running hooks:

```bash
colourme --dry-run Gruvbox
```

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
