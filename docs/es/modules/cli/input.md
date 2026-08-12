---
title: input
description: Lee texto mediante tyrus:cli.
---

# input

`input` lee un valor de texto desde el terminal.

```tyrus
import { input } from "tyrus:cli";

const name: string = input({
    message: "Project name?",
    pattern: /^[a-z][a-z0-9-]*$/,
    patternMessage: "lowercase, start with a letter",
});
```

## Firma

<SignatureBlock>input(options: InputOptions): string</SignatureBlock>
