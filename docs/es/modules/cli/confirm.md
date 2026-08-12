---
title: confirm
description: Lee confirmación sí/no mediante tyrus:cli.
---

# confirm

`confirm` pregunta una respuesta sí/no y retorna `boolean`.

<SignatureBlock>confirm(options: ConfirmOptions): boolean</SignatureBlock>


```tyrus
import { confirm } from "tyrus:cli";

const ok: boolean = confirm({
    message: "Continue?",
    default: true,
    yes: "Yes",
    no: "No",
});
```
