---
title: multiselect
description: Lee múltiples elecciones mediante tyrus:cli.
---

# multiselect

`multiselect` permite elegir múltiples strings de una lista.

```tyrus
import { multiselect } from "tyrus:cli";

const features: string[] = multiselect({
    message: "Features?",
    choices: ["http", "fmt", "lint"],
});
```

## Firma

<SignatureBlock>multiselect(options: MultiSelectOptions): string[]</SignatureBlock>
