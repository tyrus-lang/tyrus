---
title: input
description: Read text input through tyrus:cli.
---

# input

`input` reads a text value from the terminal.

```tyrus
import { input } from "tyrus:cli";

const name: string = input({
    message: "Project name?",
    pattern: /^[a-z][a-z0-9-]*$/,
    patternMessage: "lowercase, start with a letter",
});
```

## Signature

<SignatureBlock>input(options: InputOptions): string</SignatureBlock>
