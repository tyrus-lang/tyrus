---
title: password
description: Leia entrada secreta oculta por tyrus:cli.
---

# password

`password` lê entrada oculta do terminal e pode pedir confirmação.

```tyrus
import { password } from "tyrus:cli";

const secret: string = password({
    message: "Type a password",
    confirm: true,
    confirmMessage: "Confirm password",
});
```

## Assinatura

<SignatureBlock>password(options: PasswordOptions): string</SignatureBlock>
