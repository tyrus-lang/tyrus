---
title: rsts:utils
description: Helpers nativos de texto expostos pelo rsts.
---

# rsts:utils

`rsts:utils` expõe helpers nativos de texto validados pelo compilador e implementados sem Node.js.

## Imports

```rsts
import { figlet, styleText } from "rsts:utils";
```

## Itens exportados

| Item | Assinatura | Finalidade |
|------|------------|------------|
| [`styleText`](./style-text.md) | `styleText(format, text) => string` | Aplica estilos ANSI de terminal ao texto. |
| [`figlet`](./figlet.md) | `(text: string, font?: "standard" | "small" | "big" | "slant") => string` | Renderiza texto como arte ASCII FIGlet. |

::: tip Variáveis de ambiente não são importadas de rsts:utils
Acesso tipado ao ambiente usa `process.env` configurado por `security.envFile`; veja [Variáveis de ambiente](../../docs/environment.md).
:::
