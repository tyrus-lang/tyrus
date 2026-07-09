---
title: confirm
description: Read yes/no input through rsts:cli.
---

# confirm

`confirm` asks for a yes/no answer and returns `boolean`.

```rsts
import { confirm } from "rsts:cli";

const ok: boolean = confirm({
    message: "Continue?",
    default: true,
    yes: "Yes",
    no: "No",
});
```

## Signature

```typescript
confirm(options: ConfirmOptions): boolean
```
