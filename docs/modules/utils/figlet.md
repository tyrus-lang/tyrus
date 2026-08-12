---
title: figlet
description: FIGlet banner rendering through the native tyrus:utils module.
---

# figlet

`figlet` renders text into FIGlet ASCII-art banners.

```tyrus
import { figlet, styleText } from "tyrus:utils";

const banner: string = figlet("TYRUS", "slant");
console.error(styleText("cyan", banner));
```

## Signature

<SignatureBlock>figlet(text: string, font?: "standard" | "small" | "big" | "slant"): string</SignatureBlock>

The optional font must be a supported string literal. Unknown fonts and runtime font variables are reported by diagnostics.
