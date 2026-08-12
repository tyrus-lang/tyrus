---
title: confirm
description: Leia confirmação sim/não por tyrus:cli.
---

# confirm

`confirm` pergunta uma resposta sim/não e retorna `boolean`.

```tyrus
import { confirm } from "tyrus:cli";

const ok: boolean = confirm({
    message: "Continue?",
    default: true,
    yes: "Yes",
    no: "No",
});
```

## Assinatura

<SignatureBlock>confirm(options: ConfirmOptions): boolean</SignatureBlock>
