# Getting started

`colourme` renders a colour scheme into one or more files. A run needs three
things:

1. a **config** describing which templates to render and where to write them,
2. a **scheme** containing the colour values,
3. one or more **templates** containing `{{ ... }}` expressions.

## Install

From crates.io:

```bash
cargo install colourme
```

From Git:

```bash
cargo install --git https://github.com/lukamanitta/colourme
```

With Nix:

```bash
nix profile install github:lukamanitta/colourme
```

`colourme` supports Linux and macOS. Windows is not currently supported.

## First render

The repository contains a runnable example:

```bash
git clone https://github.com/lukamanitta/colourme
cd colourme

cargo run -- \
  --config examples/basic/config.toml \
  --schemes-dir examples/basic/schemes \
  --dest-root /tmp/colourme-example \
  Example
```

That writes `/tmp/colourme-example/example.conf`:

```text
primary = #ff7a45
secondary = #36cfc9
background = #1f1f1f
```

The template uses `#{{hex:...}}` because `hex` output does not include a
leading `#`.

## The default layout

Without explicit flags, `colourme` looks in the XDG config directory:

```text
$XDG_CONFIG_HOME/colourme/config.toml
$XDG_CONFIG_HOME/colourme/schemes/<scheme>.toml
```

If `XDG_CONFIG_HOME` is unset or empty, the base is `$HOME/.config`.

```bash
colourme --list
colourme Gruvbox
```

## Inspect before writing

```bash
colourme --dry-run Gruvbox
```

`--dry-run` resolves everything, prints the planned writes, and runs no hooks.
Use `--diff` to print the exact rendered change as a unified diff on stdout
without writing or running hooks; it implies `--dry-run`.

## Where to go next

- [Configuration](configuration.md) — config schema and path resolution
- [Template language](template-language.md) — formats, expressions, and functions
- [CLI reference](cli.md) — every flag, environment variable, and exit code
- [Security](security.md) — the `post_hook` trust model
