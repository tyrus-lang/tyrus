---
title: readFileSync
description: Lee archivos UTF-8 mediante el módulo nativo tyrus:fs.
---

# readFileSync

`readFileSync` lee un archivo mediante el módulo nativo de filesystem y devuelve su contenido como string.

```tyrus
import { readFileSync } from "tyrus:fs";

const readme: string = readFileSync("README.md", "utf8");
console.log(readme); // "# project"
```

## Firma

```tyrus
readFileSync(path: string, encoding: string): string
```

`encoding` acepta `"utf8"` y `"utf-8"`.

::: danger Falla de runtime
Si el archivo no puede leerse, el programa generado escribe el error de filesystem en stderr y termina con status distinto de cero.
:::

## Con tipos explícitos

```tyrus
import { readFileSync } from "tyrus:fs";

const path: string = "config.json";
const contents: string = readFileSync(path, "utf8");

console.log(contents); // "{ ... }"
```
