---
title: confirm
description: Leia confirmação sim/não por rsts:cli.
---

# confirm

`confirm` pergunta uma resposta sim/não e retorna `boolean`.

```rsts
import { confirm } from "rsts:cli";

const ok: boolean = confirm({
    message: "Continue?",
    default: true,
    yes: "Yes",
    no: "No",
});
```

## Assinatura

```typescript
confirm(options: ConfirmOptions): boolean
```
