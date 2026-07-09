---
title: rsts:cli
description: Native interactive terminal prompt helpers for rsts command-line programs.
---

# rsts:cli

`rsts:cli` contains native prompt helpers for interactive terminal programs. Prompt UI is terminal chrome and should stay on stderr so stdout remains clean for data output.

## Imports

```rsts
import { confirm, input, integer, multiselect, number, password, select } from "rsts:cli";
```

## Exported Items

| Item | Signature | Purpose |
|------|-----------|---------|
| [`input`](./input.md) | `(options: InputOptions) => string` | Reads a text value. |
| [`password`](./password.md) | `(options: PasswordOptions) => string` | Reads a hidden secret value, optionally with confirmation. |
| [`confirm`](./confirm.md) | `(options: ConfirmOptions) => boolean` | Reads a yes/no answer. |
| [`select`](./select.md) | `(options: SelectOptions) => string` | Lets the user choose one option. |
| [`multiselect`](./multiselect.md) | `(options: MultiSelectOptions) => string[]` | Lets the user choose multiple options. |
| [`number`](./number.md) | `(options: NumberOptions) => f64` | Reads a floating-point number. |
| [`integer`](./integer.md) | `(options: IntegerOptions) => i64` | Reads an integer. |

::: tip Text styling lives in rsts:utils
Use [`styleText`](../utils/style-text.md) and [`figlet`](../utils/figlet.md) from `rsts:utils` for banners and ANSI styling.
:::
