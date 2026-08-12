---
title: figlet
description: Renderização de banner FIGlet pelo módulo nativo tyrus:utils.
---

# figlet

`figlet` renderiza texto em banners de arte ASCII FIGlet.

<SignatureBlock>figlet(text: string, font?: "standard" | "small" | "big" | "slant"): string</SignatureBlock>



```tyrus
import { figlet, styleText } from "tyrus:utils";

const banner: string = figlet("TYRUS", "slant");
console.error(styleText("cyan", banner));
```
A fonte opcional deve ser uma string literal suportada. Fontes desconhecidas e variáveis de fonte em runtime são reportadas por diagnósticos.
