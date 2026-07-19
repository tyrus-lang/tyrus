---
title: tyrus:fs
description: APIs síncronas nativas de filesystem basadas en el runtime de tyrus.
---

# tyrus:fs

`tyrus:fs` expone operaciones nativas de filesystem basadas en Rust `std::fs`. Hoy es síncrono por diseño, lo que simplifica scripts, generadores de proyecto y herramientas CLI.

## Imports

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";
```

## Funciones

| Función | Firma | Finalidad |
|---------|-------|-----------|
| [`readFileSync`](./read-file.md) | `(path: string, encoding: string) => string` | Lee un archivo UTF-8 como string. |
| [`writeFileSync`](./write-file.md) | `(path: string, data: string, encoding?: string) => void` | Escribe una string en un archivo. |

::: warning Los errores de archivo abortan el programa
Las fallas de filesystem hoy son fallas de runtime. Imprimen un error en stderr y terminan con status distinto de cero.
:::

## Ejemplo

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

writeFileSync("message.txt", "hello from tyrus", "utf8");
const message: string = readFileSync("message.txt", "utf8");

console.log(message); // "hello from tyrus"
```
