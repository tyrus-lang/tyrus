---
title: rsts:utils
description: Helpers utilitarios nativos expuestos por rsts.
---

# rsts:utils

`rsts:utils` agrupa helpers nativos pequeños que son útiles en aplicaciones sin depender de Node.js.

## Imports

```typescript
import { env } from "rsts:utils";
```

## Acceso al entorno

Consulta [Acceso al entorno](./env.md) para la referencia enfocada.

Usa `env` para lecturas explícitas de variables de entorno.

```typescript
import { env } from "rsts:utils";

const mode: string = env("APP_MODE") ?? "development";
console.log(mode);
```

## Frontera de runtime

Las APIs utilitarias deben mantener sintaxis TypeScript-like en el código fuente y delegar el trabajo al runtime basado en Rust. Las APIs que pueden fallar deben documentar su comportamiento de error antes de tratarse como estables.
