---
title: rsts:cli
description: Native terminal UI helpers for rsts command-line programs.
---

# rsts:cli

`rsts:cli` contains native helpers for interactive terminal programs. Output that belongs to terminal UI chrome is written to stderr so stdout stays clean for data output and shell pipelines.

## Imports

```typescript
import { confirm, figlet, prompt, select, spinner, styleText } from "rsts:cli";
```

## Prompts

See the [Prompts](./prompts.md) page for the focused reference.

Use prompts for small interactive flows that need typed user input.

```typescript
import { confirm, prompt, select } from "rsts:cli";

const name: string = prompt("Project name");
const template: string = select("Template", ["api", "cli", "minimal"]);
const install: boolean = confirm("Install dependencies?");

console.log(name);
console.log(template);
console.log(install);
```

## Terminal Styling

See the [Terminal Styling](./terminal-styling.md) page for examples of `styleText`, `figlet`, and `spinner`.

`styleText` formats terminal text without forcing programs to mix UI chrome into stdout.

```typescript
import { styleText } from "rsts:cli";

console.error(styleText("green", "ready"));
console.error(styleText(["bold", "cyan"], "rsts"));
```

## Figlet

`figlet` renders banner text for command-line tools.

```typescript
import { figlet } from "rsts:cli";

console.error(figlet("rsts"));
```

## Spinner

Use `spinner` for long-running CLI work. Keep final machine-readable results in stdout.

```typescript
import { spinner } from "rsts:cli";

const progress = spinner("Building");
progress.start();
progress.succeed("Built");
```
