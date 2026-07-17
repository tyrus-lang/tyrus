---
title: figlet
description: Renderização de banner FIGlet pelo módulo nativo tyrus:utils.
---

# figlet

`figlet` renderiza texto em banners de arte ASCII FIGlet.

```tyrus
import { figlet, styleText } from "tyrus:utils";

const banner: string = figlet("TYRUS", "slant");
console.error(styleText("cyan", banner));
```

## Assinatura

```tyrus
figlet(text: string, font?: "standard" | "small" | "big" | "slant"): string
```

A fonte opcional deve ser uma string literal suportada. Fontes desconhecidas e variáveis de fonte em runtime são reportadas por diagnósticos.
