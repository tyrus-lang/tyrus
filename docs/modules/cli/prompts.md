---
title: Prompts
description: Interactive prompt helpers from rsts:cli.
---

# Prompts

`rsts:cli` prompt helpers collect typed input from the terminal while keeping UI chrome on stderr.

```rsts
import { confirm, prompt, select } from "rsts:cli";

const projectName: string = prompt("Project name");
const target: string = select("Target", ["script", "cli", "api"]);
const install: boolean = confirm("Install dependencies?");

console.log(projectName);
console.log(target);
console.log(install);
```

::: tip Keep scripts pipe-friendly
Prompt labels, choices, and progress should be terminal UI output. Final machine-readable values should stay on stdout only when your program intentionally prints data.
:::
