---
title: multiselect
description: Read multiple choices through tyrus:cli.
---

# multiselect

`multiselect` lets the user choose multiple strings from a list.

<SignatureBlock>multiselect(options: MultiSelectOptions): string[]</SignatureBlock>


```tyrus
import { multiselect } from "tyrus:cli";

const features: string[] = multiselect({
    message: "Features?",
    choices: ["http", "fmt", "lint"],
});
```
