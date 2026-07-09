---
title: Acesso ao ambiente
description: Leia variáveis de ambiente por rsts:utils.
---

# Acesso ao ambiente

Use `env` para ler variáveis de ambiente explicitamente.

```rsts
import { env } from "rsts:utils";

const mode: string = env("APP_MODE") ?? "development";
const port: string = env("PORT") ?? "3000";

console.log(mode);
console.log(port);
```

::: tip Prefira defaults explícitos
Variáveis de ambiente são fronteiras externas. Use `??` para tornar o fallback visível.
:::
