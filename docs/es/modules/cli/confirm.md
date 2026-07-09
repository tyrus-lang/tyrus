---
title: confirm
description: Lee confirmación sí/no mediante rsts:cli.
---

# confirm

`confirm` pregunta una respuesta sí/no y retorna `boolean`.

```rsts
import { confirm } from "rsts:cli";

const ok: boolean = confirm({
    message: "Continue?",
    default: true,
    yes: "Yes",
    no: "No",
});
```

## Firma

```typescript
confirm(options: ConfirmOptions): boolean
```
