---
title: writeFileSync
description: Escribe archivos UTF-8 mediante el módulo nativo tyrus:fs.
---

# writeFileSync

`writeFileSync` escribe datos string en un archivo mediante el módulo nativo de filesystem.

```tyrus
import { writeFileSync } from "tyrus:fs";

writeFileSync("message.txt", "hello from tyrus", "utf8");
```

## Firma

```tyrus
writeFileSync(path: string, data: string, encoding: string): void
```

El argumento `encoding` es obligatorio y acepta `"utf8"` y `"utf-8"`.

::: warning Mantén stdout limpio
Usa escritura de archivos para artefactos y `console.log` para salida normal del programa. Los errores de filesystem en runtime se escriben en stderr.
:::

## Copiar un archivo

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

const source: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", source, "utf8");
```
