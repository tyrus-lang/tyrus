---
title: Módulos nativos
description: APIs de runtime expuestas mediante rutas de import estables tyrus:*.
---

# Módulos nativos

Los módulos nativos exponen funcionalidades de runtime mediante rutas de import estables `tyrus:*`. Mantienen la API en el código fuente con estilo TypeScript-like mientras la implementación está basada en Rust y enlazada en binarios nativos.

## Módulos disponibles

| Módulo | Finalidad |
|--------|-----------|
| [`tyrus:fs`](./fs/) | Lectura y escritura síncrona de archivos para programas nativos. |
| [`tyrus:http`](./http/) | Servidor HTTP, rutas, respuesta, status y helpers orientados a API. |
| [`tyrus:cli`](./cli/) | Helpers interactivos de prompt de terminal. |
| [`tyrus:utils`](./utils/) | Helpers nativos de texto como estilo ANSI y banners FIGlet. |
| [`tyrus:crypto`](./crypto/) | Primitivas criptográficas: digest, HMAC, AES-256-GCM, Argon2, JWT y aleatorio seguro. |

## Estilo de import

```tyrus
import { readFileSync } from "tyrus:fs";
import { HttpStatus } from "tyrus:http";
import { input } from "tyrus:cli";
import { styleText } from "tyrus:utils";
import { digest, hmac, cipher, jwt } from "tyrus:crypto";
```

Imports `tyrus:*` son resueltos por el compilador. No son paquetes npm y no dependen de Node.js.

## Frontera de runtime

Los módulos nativos deben documentar imports públicos, tipos de retorno, comportamiento de error y diagnósticos antes de tratarse como estables. Las APIs que imprimen UI chrome de terminal usan stderr para mantener stdout reservado a la salida normal del programa.
