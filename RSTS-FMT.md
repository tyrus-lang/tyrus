# rsts-fmt Configuration

The formatter reads `rsts-fmt.json` from the project root. All keys are optional;
defaults are used when a key is absent.

- [`array_expand`](#array_expand)
- [`arrow_parens`](#arrow_parens)
- [`blank_lines`](#blank_lines)
- [`blank_lines_around_blocks`](#blank_lines_around_blocks)
- [`brace_spacing`](#brace_spacing)
- [`brace_style`](#brace_style)
- [`final_newline`](#final_newline)
- [`indent_style`](#indent_style)
- [`indent_width`](#indent_width)
- [`imports_sort`](#imports_sort)
- [`line_width`](#line_width)
- [`object_expand`](#object_expand)
- [`quote_style`](#quote_style)
- [`remove_unused_imports`](#remove_unused_imports)
- [`semicolons`](#semicolons)
- [`trailing_comma`](#trailing_comma)

---

## `array_expand`

Controls when an array literal is expanded to multi-line.

| Default    | Values                       |
|------------|------------------------------|
| `"simple"` | `"simple"`, `"expand-all"`   |

- `"simple"` — expand only when at least one element is a complex expression
  (function call, method call, nested literal, operator, etc.)
  Example: `["a", "b", "c"]` stays inline; `[foo(1), bar(2)]` expands.
- `"expand-all"` — always expand if there are multiple elements.

---

## `arrow_parens`

Controls whether parentheses wrap a single arrow-function parameter.

| Default     | Values                     |
|-------------|----------------------------|
| `"always"`  | `"always"`, `"as-needed"` |

- `"always"` — always include parentheses: `(x) => x`
- `"as-needed"` — omit parentheses around a single parameter: `x => x`

---

## `blank_lines`

Controls blank lines between top-level items (imports, declarations, statements).

| Default      | Values                   |
|--------------|--------------------------|
| `"collapse"` | `"collapse"`, `"off"`    |

- `"collapse"` — add blank lines between imports and items sections and
  around control flow blocks (if, while, for) inside function bodies.
  Original blank lines between other statements are preserved.
- `"off"` — blank line handling is disabled. The formatter still runs all
  formatting rules, but does not add or preserve blank lines.

---

## `blank_lines_around_blocks`

When enabled, adds a blank line before and after block statements (if, for, for...of, while, do...while, match, switch) and function declarations.

| Default | Values          |
|---------|-----------------|
| `true`  | `true`, `false` |

- `true` — insert blank lines around block statements and functions.
- `false` — no extra blank lines; blocks are adjacent to surrounding statements.

---

## `brace_spacing`

Whether to print a space between curly braces and their content.

| Default | Values          |
|---------|-----------------|
| `true`  | `true`, `false` |

- `true` — `{ x: 1 }`
- `false` — `{x: 1}`

---

## `brace_style`

Controls placement of opening braces.

| Default        | Values                          |
|----------------|---------------------------------|
| `"same-line"`  | `"same-line"`, `"next-line"`    |

- `"same-line"` — `if (cond) {`
- `"next-line"` — `if (cond)\n{`

---

## `final_newline`

Controls whether a trailing newline is added at the end of the file.

| Default | Values          |
|---------|-----------------|
| `true`  | `true`, `false` |

- `true` — ensure the file ends with a newline character.
- `false` — omit the trailing newline.

---

## `indent_style`

| Default    | Values                |
|------------|-----------------------|
| `"spaces"` | `"tab"`, `"spaces"`   |

---

## `indent_width`

Number of spaces per indentation level (used when `indent_style` is `"spaces"`).

| Default | Values |
|---------|--------|
| `4`     | integer ≥ 0 |

---

## `imports_sort`

Controls whether import declarations are sorted alphabetically and grouped by
source type.

| Default | Values          |
|---------|-----------------|
| `true`  | `true`, `false` |

- `true` — sort imports alphabetically by module path, ignoring
  `./`, `../`, `../../` prefixes. Language module imports (`rsts:…`) are
  always placed at the top, followed by a blank line, then code imports.
- `false` — preserve the original import order from the source file.

---

## `line_width`

Maximum line length in characters. Arrays, object literals, function-call
arguments, and ternary expressions that exceed this limit are automatically
expanded to multi-line.

| Default | Values |
|---------|--------|
| `80`    | integer ≥ 0 |

---

## `object_expand`

Controls when an object literal is expanded to multi-line.

| Default    | Values                       |
|------------|------------------------------|
| `"simple"` | `"simple"`, `"expand-all"`   |

- `"simple"` — expand only when at least one value is a complex expression.
  Example: `{ x: 1, y: 2 }` stays inline; `{ x: foo(1) }` expands.
- `"expand-all"` — always expand if there are multiple fields.

---

## `quote_style`

Preferred quotation mark for string literals.

| Default    | Values                   |
|------------|--------------------------|
| `"double"` | `"double"`, `"single"`   |

---

## `remove_unused_imports`

Removes unused import specifiers when enabled. If all specifiers in an import
declaration are unused, the whole import declaration is removed.

| Default | Values          |
|---------|-----------------|
| `true`  | `true`, `false` |

- `true` — remove imported names that are not used in values or type positions.
- `false` — keep imports exactly as parsed, only formatting their layout.

---

## `semicolons`

Controls semicolon usage.

| Default     | Values               |
|-------------|----------------------|
| `"always"`  | `"always"`, `"none"` |

- `"always"` — statements always end with `;`
- `"none"` — omit semicolons

---

## `trailing_comma`

Controls whether a trailing comma is added after the last element in
multi-line arrays and objects.

| Default | Values                |
|---------|-----------------------|
| `"es5"` | `"es5"`, `"all"`, `"none"` |

- `"es5"` — add trailing comma where valid in ES5 (arrays, objects)
- `"all"` — add trailing comma everywhere (same effect as `"es5"` currently)
- `"none"` — never add trailing comma
