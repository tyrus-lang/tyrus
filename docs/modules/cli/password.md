---
title: password
description: Read hidden secret input through rsts:cli.
---

# password

`password` reads hidden terminal input and can ask for confirmation.

```rsts
import { password } from "rsts:cli";

const secret: string = password({
    message: "Type a password",
    confirm: true,
    confirmMessage: "Confirm password",
});
```

## Signature

```typescript
password(options: PasswordOptions): string
```
