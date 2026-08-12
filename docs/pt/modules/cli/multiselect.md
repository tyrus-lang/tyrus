---
title: multiselect
description: Leia múltiplas escolhas por tyrus:cli.
---

# multiselect

`multiselect` permite escolher múltiplas strings de uma lista.

<SignatureBlock>multiselect(options: MultiSelectOptions): string[]</SignatureBlock>


```tyrus
import { multiselect } from "tyrus:cli";

const features: string[] = multiselect({
    message: "Features?",
    choices: ["http", "fmt", "lint"],
});
```
