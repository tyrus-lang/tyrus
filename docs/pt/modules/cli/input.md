---
title: input
description: Leia texto por tyrus:cli.
---

# input

`input` lê um valor de texto do terminal.

```tyrus
import { input } from "tyrus:cli";

const name: string = input({
    message: "Project name?",
    pattern: /^[a-z][a-z0-9-]*$/,
    patternMessage: "lowercase, start with a letter",
});
```

## Assinatura

<SignatureBlock>input(options: InputOptions): string</SignatureBlock>
