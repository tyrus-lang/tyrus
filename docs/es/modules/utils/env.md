---
title: Acceso al entorno
description: Lee variables de entorno mediante rsts:utils.
---

# Acceso al entorno

Usa `env` para leer variables de entorno explícitamente.

```rsts
import { env } from "rsts:utils";

const mode: string = env("APP_MODE") ?? "development";
const port: string = env("PORT") ?? "3000";

console.log(mode);
console.log(port);
```

::: tip Prefiere defaults explícitos
Las variables de entorno son fronteras externas. Usa `??` para hacer visible el fallback.
:::
