---
title: Formatter
description: Complete tyrus-fmt command and configuration reference.
---

# Formatter

`tyrus fmt` formats `.tyr` source files from the project root. The formatter reads `tyrus-fmt.json` when it exists; every key is optional and omitted keys use the built-in default.

## Commands

<!-- @include: ../.fragments/tooling/formatter-commands.md -->

`tyrus fmt` rewrites project files in place. `--check` verifies formatting without writing files and is the CI-friendly mode. `--stdout` prints formatted output for explicit paths. `--init` creates or updates `tyrus-fmt.json` by adding missing options while preserving existing values. `--default` resets `tyrus-fmt.json` to the full default configuration.

## Example Configuration

<!-- @include: ../.fragments/tooling/formatter-example-config.md -->

## Options

| Option | Default | Values | Purpose |
|--------|---------|--------|---------|
| `array_expand` | `"simple"` | `"simple"`, `"expand-all"` | Controls when array literals expand to multiple lines. |
| `blank_lines` | `"collapse"` | `"collapse"`, `"off"` | Controls blank lines between imports, declarations, statements, and control-flow blocks. |
| `blank_lines_around_blocks` | `true` | `true`, `false` | Adds blank lines before and after block statements and function declarations. |
| `blank_lines_around_decorations` | `true` | `true`, `false` | Adds separation around decorated interface/type fields. |
| `brace_spacing` | `true` | `true`, `false` | Prints object literals as `{ x: 1 }` or `{x: 1}`. |
| `brace_style` | `"same-line"` | `"same-line"`, `"next-line"` | Controls opening braces for function bodies and control-flow blocks. |
| `final_newline` | `true` | `true`, `false` | Ensures the file ends with a trailing newline. |
| `indent_style` | `"spaces"` | `"spaces"`, `"tab"` | Selects spaces or tabs for indentation. |
| `indent_width` | `4` | integer `>= 0` | Number of spaces per indentation level when `indent_style` is `"spaces"`. |
| `imports_sort` | `true` | `true`, `false` | Sorts imports by module path and keeps `tyrus:*` module imports first. |
| `line_width` | `80` | integer `>= 0` | Expands arrays, objects, call arguments, and ternaries that exceed the configured width. |
| `object_expand` | `"simple"` | `"simple"`, `"expand-all"` | Controls when object literals expand to multiple lines. |
| `pipeline_chain_layout` | `"line-by-line"` | `"line-by-line"`, `"inline"` | Controls layout for chains that use more than one `|>`. |
| `prefer_arrow_function` | `false` | `true`, `false` | Forces every top-level function declaration to the arrow form (`true`), or leaves each one in whichever form it was written, mixing `function` and arrow freely (`false`). |
| `quote_style` | `"double"` | `"double"`, `"single"` | Selects preferred string literal quotes. |
| `remove_unused_imports` | `true` | `true`, `false` | Removes unused import specifiers or entire unused import declarations. |
| `trailing_comma` | `"es5"` | `"es5"`, `"all"`, `"none"` | Controls trailing commas in multi-line arrays and objects. |

## Decorated Fields

`blank_lines_around_decorations` keeps validator-heavy interfaces readable.

<!-- @include: ../.fragments/tooling/formatter-decorated-fields.md -->

## Before and After

<!-- @include: ../.fragments/tooling/formatter-before.md -->

<!-- @include: ../.fragments/tooling/formatter-after.md -->

::: tip Use `--check` in CI
`tyrus fmt --check` verifies formatting without writing files, which makes it the right command for pull requests and release pipelines.
:::

## Pipeline Layout

`pipeline_chain_layout` is useful for functional transformations because each step stays easy to scan.

<!-- @include: ../.fragments/tooling/formatter-pipeline-layout.md -->

Set it to `"inline"` when the project prefers compact short chains.

<!-- @include: ../.fragments/tooling/formatter-pipeline-inline.md -->
