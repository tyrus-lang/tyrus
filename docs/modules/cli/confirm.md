---
title: confirm
description: Read yes/no input through tyrus:cli.
---

# confirm

`confirm` asks for a yes/no answer and returns `boolean`.

```tyrus
import { confirm } from "tyrus:cli";

const ok: boolean = confirm({
    message: "Continue?",
    default: true,
    yes: "Yes",
    no: "No",
});
```

## Signature

<SignatureBlock>confirm(options: ConfirmOptions): boolean</SignatureBlock>
