---
title: isTTY
description: Informa si stdout es una terminal interactiva mediante tyrus:cli.
---

# isTTY

`isTTY` informa si stdout está conectado a una terminal interactiva y devuelve `boolean`.

<SignatureBlock>isTTY(): boolean</SignatureBlock>

```tyrus
import { isTTY } from "tyrus:cli";

const interactive: boolean = isTTY();
if (interactive) {
    console.log("stdout is a terminal");
}
```

::: tip Protege tus prompts
Un prompt aborta cuando stdin no es un TTY. Consulta `isTTY()` antes y ofrece un fallback no interactivo cuando devuelva `false`.
:::