---
title: figlet
description: Renderização de banner FIGlet pelo módulo nativo rsts:utils.
---

# figlet

`figlet` renderiza texto em banners de arte ASCII FIGlet.

```rsts
import { figlet, styleText } from "rsts:utils";

const banner: string = figlet("RSTS", "slant");
console.error(styleText("cyan", banner));
```

## Assinatura

```typescript
figlet(text: string, font?: "standard" | "small" | "big" | "slant"): string
```

A fonte opcional deve ser uma string literal suportada. Fontes desconhecidas e variáveis de fonte em runtime são reportadas por diagnósticos.
