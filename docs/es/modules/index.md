---
title: Módulos nativos
description: APIs de runtime expuestas mediante rutas de import estables rsts:*.
---

# Módulos nativos

Los módulos nativos exponen funcionalidades de runtime mediante rutas de import estables `rsts:*`. Mantienen la API en el código fuente con estilo TypeScript-like mientras la implementación está basada en Rust y enlazada en binarios nativos.

## Módulos disponibles

| Módulo | Finalidad |
|--------|-----------|
| [`rsts:fs`](./fs/) | Lectura y escritura síncrona de archivos para programas nativos. |
| [`rsts:http`](./http/) | Servidor HTTP, rutas, respuesta, status y helpers orientados a API. |
| [`rsts:cli`](./cli/) | Prompts de terminal, estilos, spinners y helpers de presentación CLI. |
| [`rsts:utils`](./utils/) | Pequeñas utilidades de runtime como acceso al entorno. |

## Estilo de import

```typescript
import { readFileSync } from "rsts:fs";
import { HttpStatus } from "rsts:http";
import { prompt } from "rsts:cli";
import { env } from "rsts:utils";
```

Imports `rsts:*` son resueltos por el compilador. No son paquetes npm y no dependen de Node.js.

## Frontera de runtime

Los módulos nativos deben documentar imports públicos, tipos de retorno, comportamiento de error y diagnósticos antes de tratarse como estables. Las APIs que imprimen UI chrome de terminal usan stderr para mantener stdout reservado a la salida normal del programa.
