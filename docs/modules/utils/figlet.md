---
title: figlet
description: FIGlet banner rendering through the native rsts:utils module.
---

# figlet

`figlet` renders text into FIGlet ASCII-art banners.

```rsts
import { figlet, styleText } from "rsts:utils";

const banner: string = figlet("RSTS", "slant");
console.error(styleText("cyan", banner));
```

## Signature

```typescript
figlet(text: string, font?: "standard" | "small" | "big" | "slant"): string
```

The optional font must be a supported string literal. Unknown fonts and runtime font variables are reported by diagnostics.
