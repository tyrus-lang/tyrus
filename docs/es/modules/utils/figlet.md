---
title: figlet
description: Renderización de banner FIGlet mediante el módulo nativo tyrus:utils.
---

# figlet

`figlet` renderiza texto en banners de arte ASCII FIGlet.

```tyrus
import { figlet, styleText } from "tyrus:utils";

const banner: string = figlet("TYRUS", "slant");
console.error(styleText("cyan", banner));
```

## Firma

<SignatureBlock>figlet(text: string, font?: "standard" | "small" | "big" | "slant"): string</SignatureBlock>

La fuente opcional debe ser una string literal soportada. Fuentes desconocidas y variables de fuente en runtime son reportadas por diagnósticos.
