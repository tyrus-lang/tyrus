---
title: isTTY
description: Report whether stdout is an interactive terminal through tyrus:cli.
---

# isTTY

`isTTY` reports whether stdout is attached to an interactive terminal and returns `boolean`.

<SignatureBlock>isTTY(): boolean</SignatureBlock>

```tyrus
import { isTTY } from "tyrus:cli";

const interactive: boolean = isTTY();
if (interactive) {
    console.log("stdout is a terminal");
}
```

::: tip Guard your prompts
A prompt aborts when stdin is not a TTY. Check `isTTY()` first and offer a non-interactive fallback when it returns `false`.
:::