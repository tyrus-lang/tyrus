---
title: password
description: Read hidden secret input through tyrus:cli.
---

# password

`password` reads hidden terminal input and can ask for confirmation.

```tyrus
import { password } from "tyrus:cli";

const secret: string = password({
    message: "Type a password",
    confirm: true,
    confirmMessage: "Confirm password",
});
```

## Signature

<SignatureBlock>password(options: PasswordOptions): string</SignatureBlock>
