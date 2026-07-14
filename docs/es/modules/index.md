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
| [`rsts:cli`](./cli/) | Helpers interactivos de prompt de terminal. |
| [`rsts:utils`](./utils/) | Helpers nativos de texto como estilo ANSI y banners FIGlet. |
| [`rsts:crypto`](./crypto/) | Primitivas criptográficas: digest, HMAC, AES-256-GCM, Argon2, JWT y aleatorio seguro. |

## Estilo de import

```rsts
import { readFileSync } from "rsts:fs";
import { HttpStatus } from "rsts:http";
import { input } from "rsts:cli";
import { styleText } from "rsts:utils";
import { sha256, hmacSha256, cipher, jwt } from "rsts:crypto";
```

Imports `rsts:*` son resueltos por el compilador. No son paquetes npm y no dependen de Node.js.

## Frontera de runtime

Los módulos nativos deben documentar imports públicos, tipos de retorno, comportamiento de error y diagnósticos antes de tratarse como estables. Las APIs que imprimen UI chrome de terminal usan stderr para mantener stdout reservado a la salida normal del programa.
