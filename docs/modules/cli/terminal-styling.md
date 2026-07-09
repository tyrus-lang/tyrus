---
title: Terminal Styling
description: styleText, figlet, and spinner examples from rsts:cli.
---

# Terminal Styling

`rsts:cli` includes helpers for polished command-line interfaces.

## styleText

```rsts
import { styleText } from "rsts:cli";

console.error(styleText("green", "created"));
console.error(styleText(["bold", "cyan"], "rsts"));
```

## figlet

```rsts
import { figlet } from "rsts:cli";

console.error(figlet("rsts"));
```

## spinner

```rsts
import { spinner } from "rsts:cli";

const progress = spinner("Building");
progress.start();
progress.succeed("Built");
```

::: warning Prefer stderr for terminal UI
Use stderr for styled messages, banners, and progress so stdout remains clean for data.
:::
