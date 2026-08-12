---
title: password
description: Lee entrada secreta oculta mediante tyrus:cli.
---

# password

`password` lee entrada oculta del terminal y puede pedir confirmación.

<SignatureBlock>password(options: PasswordOptions): string</SignatureBlock>


```tyrus
import { password } from "tyrus:cli";

const secret: string = password({
    message: "Type a password",
    confirm: true,
    confirmMessage: "Confirm password",
});
```
