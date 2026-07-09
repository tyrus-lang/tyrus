---
title: rsts:utils
description: Helpers nativos de texto expuestos por rsts.
---

# rsts:utils

`rsts:utils` expone helpers nativos de texto validados por el compilador e implementados sin Node.js.

## Imports

```rsts
import { figlet, styleText } from "rsts:utils";
```

## Ítems exportados

| Ítem | Firma | Finalidad |
|------|-------|-----------|
| [`styleText`](./style-text.md) | `styleText(format, text) => string` | Aplica estilos ANSI de terminal al texto. |
| [`figlet`](./figlet.md) | `(text: string, font?: "standard" | "small" | "big" | "slant") => string` | Renderiza texto como arte ASCII FIGlet. |

::: tip Las variables de entorno no se importan desde rsts:utils
El acceso tipado al entorno usa `process.env` configurado mediante `security.envFile`; consulta [Variables de entorno](../../docs/environment.md).
:::
