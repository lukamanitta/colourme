# Architecture

`colourme` is a single binary crate. The main flow is:

```text
CLI -> RunOptions -> scheme + config loading -> template rendering
    -> atomic writes -> post-hooks
```

## Modules

| Module | Responsibility |
|---|---|
| `main.rs` | CLI parsing, orchestration, warnings, listing, hooks |
| `config.rs` | Parse the config TOML into entries |
| `paths.rs` | Pure path resolution: XDG, `~`, relative paths, `--dest-root` |
| `engine.rs` | Resolve a `{{ ... }}` block against a scheme table |
| `output.rs` | Atomic writes, parent creation, symlink write-through |
| `parser/` | Lexer, parser, AST, evaluator, and builtin functions |

## Rendering pipeline

1. Load the scheme TOML and config TOML.
2. Build a `TemplateEngine` over the scheme.
3. Warn about blocks that reference missing scheme keys and have no fallback.
4. For each config entry, in declaration order:
   - resolve the template path;
   - read the template;
   - resolve every `{{ ... }}` block;
   - resolve the destination path;
   - write the rendered output atomically, or report it in dry-run mode.
   A write error aborts here, before any hook runs.
5. Run the collected `post_hook` commands, in declaration order, unless hooks
   are disabled or this is a dry run.
6. Aggregate hook failures and return one error if any failed.

## Resolution cache

Resolved blocks are cached by their exact literal text for the whole run. For
example, `{{hex:colors.primary}}` in two templates resolves once and reuses the
value. This is what makes `random_select` repeatable within a run.

Changing whitespace or argument order changes the key and produces an
independent resolution.

## Error model

Most internal functions currently return `Result<_, String>` with contextual
messages. The binary maps any runtime error to exit code `1`; clap maps usage
errors to exit code `2`.

Typed errors and a library split are planned in issues #10 and #12.
