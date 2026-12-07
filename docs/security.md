# Security and trust model

## Configs and schemes are trusted input

`colourme` treats config files, scheme files, and templates as trusted local
input. They are not a sandbox.

In particular, `post_hook` is executed with:

```sh
sh -c '<resolved command>'
```

Template expressions are substituted into the command before the shell sees
it, without shell quoting. A scheme or template value can therefore inject
shell syntax into a hook.

**Do not render untrusted configs or schemes.**

## Mitigations

- Use `--no-hooks` when rendering a config you do not fully trust.
- Use `--dry-run` to resolve and inspect the plan without writing files or
  running hooks.
- Keep configs and schemes in version control and review changes.
- Prefer hooks whose command text does not interpolate scheme values.
- If you interpolate a value, remember that quoting happens after
  substitution; it cannot make an untrusted value safe.

## Hook output

Post-hook stdout never reaches `colourme`'s stdout. It is discarded unless
`--verbose` is passed, in which case it is copied to stderr. Hook stderr is
always inherited. This keeps noisy hooks out of normal runs and piped output
without hiding failures.

## Writes

Output writes follow symlinks (write-through), create missing parent
directories, and replace the destination atomically via a temporary file and
rename. A malicious symlink target can therefore redirect a write; only run
`colourme` against destinations you control.

## Reporting

Report security-sensitive issues privately to the maintainer rather than in a
public issue. Non-sensitive hardening suggestions can use the normal issue
tracker.
