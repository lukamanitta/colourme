# colourme

[![CI](https://github.com/lukamanitta/colourme/actions/workflows/ci.yml/badge.svg)](https://github.com/lukamanitta/colourme/actions/workflows/ci.yml)

Render a colour scheme into the config files declared in a `config.toml`.
Useful for keeping a themed desktop (Hyprland, Ghostty, etc.) in sync when
switching between schemes.

`colourme` is pre-1.0. The CLI, config schema, and template language may still
change between minor releases.

## Installation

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

Shell completions for flags and scheme names are available for bash, zsh, and
fish; see [the CLI reference](docs/cli.md#shell-completions).

Linux and macOS are supported. Building from source requires Rust 1.85 or
newer.

## Quickstart

The repository includes a runnable example. From a clone:

```bash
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

The template uses `#{{hex:...}}` because `hex` output does not include the
leading `#`.

## Documentation

- [Getting started](docs/getting-started.md) — install, first render, default layout
- [Configuration](docs/configuration.md) — config schema, path resolution, hooks, writes
- [Template language](docs/template-language.md) — formats, expressions, functions, escaping
- [CLI reference](docs/cli.md) — flags, environment variables, exit codes
- [Security](docs/security.md) — the `post_hook` trust model
- [Architecture](docs/architecture.md) — modules and rendering pipeline
- [Decisions](docs/DECISIONS.md) — design decisions and trade-offs

## Development

```bash
nix develop
# or, with direnv installed:
direnv allow

cargo test
cargo run -- --dry-run Gruvbox
```

`colourme` depends on the published `colour_utils` crate. To develop against a
local checkout, temporarily add this to `Cargo.toml` and remove it before
committing:

```toml
[patch.crates-io]
colour_utils = { path = "../colour_utils" }
```

## Licence

Licensed under either of

- MIT licence ([LICENSE-MIT](LICENSE-MIT))
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project by you, as defined in the Apache-2.0 licence,
shall be dual licensed as above, without any additional terms or conditions.
