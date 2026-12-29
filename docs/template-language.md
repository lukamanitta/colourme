# Template language

Templates contain `{{ ... }}` blocks. Each block has a format and an
expression:

```text
{{hex:colors.primary}}
{{rgb:darken(colors.primary, 1.5)}}
```

Everything outside a block is copied through unchanged.

## Formats

| Format | Output | Notes |
|---|---|---|
| `hex` | `RRGGBB` | Six hex digits, **no leading `#`** |
| `hexa` | `RRGGBBAA` | Eight hex digits, **no leading `#`** |
| `rgb` | `rgb(r, g, b)` | Channels are `0..=255` |
| `rgba` | `rgba(r, g, b, a)` | Alpha is `0..=1`, trimmed to two decimals |
| `hsv` | `hsv(h, s, v)` | Hue `0..=360`, saturation/value `0..=100` |
| `str` | Plain string | Colour becomes `hex`; number becomes its numeric string |
| `num` | Numeric string | Strings are parsed as numbers; colours are rejected |

For CSS-style hex output, write the `#` yourself:

```text
background = #{{hex:colors.background}}
```

## Expressions

Expressions can be:

- **Scheme identifiers**: `colors.primary`
- **Numbers**: `0.5`, `42`
- **Inline hex literals**: `#ff0000` (exactly six digits)
- **Function calls**: `darken(colors.primary, 1.5)`

Identifiers resolve through the scheme's TOML tables. A path must end in a
string or number.

## Scheme values

Scheme values can be strings, integers, or floats. Nested tables create
dotted paths such as `colors.primary`.

Colour strings are parsed by `colour_utils` and accept:

```text
#rrggbb        rrggbb
#rrggbbaa      rrggbbaa
rgb(r, g, b)
rgba(r, g, b, a)
hsv(h, s, v)
```

## Fallbacks

Use `||` to try expressions in order. The first one that evaluates
successfully wins:

```text
background = {{hex:colors.base || hex:#1e1e2e}}
```

If a block has no fallback and references a key the scheme does not contain,
`colourme` prints a warning before rendering. Blocks with a fallback are not
warned about, because the author has explicitly allowed the key to be absent.

## Functions

### Colour constructors

| Function | Result |
|---|---|
| `hsv(h, s, v)` | Colour from hue `0..=360`, saturation/value `0..=100` |

### Colour accessors

| Function | Result |
|---|---|
| `h(colour)` | Hue as a number in `0..=360` |
| `r(colour)` | Red channel as an integer in `0..=255` |
| `g(colour)` | Green channel as an integer in `0..=255` |
| `b(colour)` | Blue channel as an integer in `0..=255` |

For example, if `colors.primary` is `"#0080ff80"`, this template renders
`0, 128, 255`. The RGB accessors ignore alpha.

```text
{{num:r(colors.primary)}}, {{num:g(colors.primary)}}, {{num:b(colors.primary)}}
```

Each accessor takes exactly one colour. Inline literals and colour expressions
such as `{{num:g(invert(#ff00ff))}}` work too. A number, a string that cannot
be parsed as a colour, or the wrong number of arguments causes an evaluation
error. Use a fallback such as `{{num:r(colors.primary) || num:0}}` to supply a
default.

### Colour operations

| Function | Result |
|---|---|
| `lighten(colour, multiplier)` | Multiplies HSV value and clamps to `0..=100` |
| `multiply_brightness(colour, multiplier)` | Same as `lighten` |
| `darken(colour, multiplier)` | Divides HSV value by `multiplier` |
| `invert(colour)` | Inverts each RGB channel |
| `invert_brightness(colour)` | Inverts HSV value, keeping hue and saturation |
| `blend(a, b, ratio)` | Linear RGB blend; `0.0` is `a`, `1.0` is `b` |

`colour` arguments accept a colour value or a scheme string that parses as a
colour.

### Selection

| Function | Result |
|---|---|
| `random_select(a, b, ...)` | Returns one argument at random |

`random_select` is cached by the exact block text for the whole run. The same
expression reused in several templates draws once and reuses that value.
Changing whitespace or argument order changes the cache key and produces an
independent draw.

## Escaping

Use `\{` and `\}` for literal braces:

```text
\{\{not a template block\}\}
```

renders:

```text
{{not a template block}}
```

## Scheme discovery

Schemes live in `<schemes-dir>/<name>.toml`. `colourme --list` prints the
available names in sorted order.

Files whose names begin with `_` are hidden from `--list` but can still be
rendered explicitly. `list` is a normal scheme name.

## Examples

```text
background = #{{hex:colors.base || hex:#1e1e2e}}
accent     = #{{hex:lighten(colors.primary, 1.2)}}
muted      = {{rgba:blend(colors.primary, colors.background, 0.35)}}
accent_hsv = {{hsv:colors.primary}}
hue        = {{num:h(colors.primary)}}
```
