---
title: select
description: Lee una elección única mediante rsts:cli.
---

# select

`select` permite elegir una string de una lista.

```rsts
import { select } from "rsts:cli";

const target: string = select({
    message: "Target?",
    choices: ["script", "cli", "api"],
});
```

## Firma

```rsts
select(options: SelectOptions): string
```
