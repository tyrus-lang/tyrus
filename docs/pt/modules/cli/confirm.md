---
title: confirm
description: Leia confirmação sim/não por tyrus:cli.
---

# confirm

`confirm` pergunta uma resposta sim/não e retorna `boolean`.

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
