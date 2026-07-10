---
title: password
description: Lee entrada secreta oculta mediante rsts:cli.
---

# password

`password` lee entrada oculta del terminal y puede pedir confirmación.

```rsts
import { password } from "rsts:cli";

const secret: string = password({
    message: "Type a password",
    confirm: true,
    confirmMessage: "Confirm password",
});
```

## Firma

```rsts
password(options: PasswordOptions): string
```
