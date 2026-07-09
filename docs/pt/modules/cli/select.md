---
title: select
description: Leia uma escolha única por rsts:cli.
---

# select

`select` permite escolher uma string de uma lista.

```rsts
import { select } from "rsts:cli";

const target: string = select({
    message: "Target?",
    choices: ["script", "cli", "api"],
});
```

## Assinatura

```typescript
select(options: SelectOptions): string
```
