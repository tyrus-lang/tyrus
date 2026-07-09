---
title: password
description: Leia entrada secreta oculta por rsts:cli.
---

# password

`password` lê entrada oculta do terminal e pode pedir confirmação.

```rsts
import { password } from "rsts:cli";

const secret: string = password({
    message: "Type a password",
    confirm: true,
    confirmMessage: "Confirm password",
});
```

## Assinatura

```typescript
password(options: PasswordOptions): string
```
