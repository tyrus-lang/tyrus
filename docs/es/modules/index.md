---
title: Módulos nativos
description: APIs de runtime expuestas mediante rutas de import estables tyrus:*.
---

# Módulos nativos

Los módulos nativos exponen funcionalidades de runtime mediante rutas de import estables `tyrus:*`. Mantienen la API en el código fuente con estilo TypeScript-like mientras la implementación está basada en Rust y enlazada en binarios nativos. Cada módulo forma parte de la distribución estándar — sin gestor de paquetes, sin npm install, sin runtime externo.

## Módulos disponibles

| Módulo | Finalidad |
|--------|-----------|
| [`tyrus:fs`](./fs/) | Lectura y escritura síncrona de archivos para programas nativos. |
| [`tyrus:http`](./http/) | Servidor HTTP, rutas, respuesta, status y helpers orientados a API. |
| [`tyrus:cli`](./cli/) | Helpers interactivos de prompt de terminal. |
| [`tyrus:utils`](./utils/) | Helpers nativos de texto como estilo ANSI y banners FIGlet. |
| [`tyrus:crypto`](./crypto/) | Primitivas criptográficas: digest, HMAC, AES-256-GCM, Argon2, JWT y aleatorio seguro. |
| [`tyrus:tasks`](./tasks/) | Gestión cooperativa de tareas async: cancelación y suspensión temporizada. |

## Estilo de import

```tyrus
import { readFileSync } from "tyrus:fs";
import { HttpStatus } from "tyrus:http";
import { input } from "tyrus:cli";
import { styleText } from "tyrus:utils";
import { digest, hmac, cipher, jwt } from "tyrus:crypto";
import { cancel, sleep } from "tyrus:tasks";
```

Imports `tyrus:*` son resueltos por el compilador. No son paquetes npm y no dependen de Node.js.

## Usando módulos juntos

Los módulos nativos componen de forma natural. Un proyecto CLI típico podría leer configuración del sistema de archivos, solicitar entrada y aplicar estilos:

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";
import { input, confirm } from "tyrus:cli";
import { styleText } from "tyrus:utils";

const name: string = input({ message: "Project name?" });
const proceed: boolean = confirm({ message: `Create "${name}"?` });

if (proceed) {
    writeFileSync(`${name}/main.tyr`, `console.log("hello from ${name}");`, "utf8");
    console.log(styleText("green", `Created ${name}`)); // "\x1b[32mCreated project\x1b[0m"
}
```

## Frontera de runtime

Los módulos nativos deben documentar imports públicos, tipos de retorno, comportamiento de error y diagnósticos antes de tratarse como estables. Las APIs que imprimen UI chrome de terminal usan stderr para mantener stdout reservado a la salida normal del programa.
