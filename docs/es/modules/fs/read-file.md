---
title: readFileSync
description: Lee archivos UTF-8 mediante el módulo nativo rsts:fs.
---

# readFileSync

`readFileSync` lee un archivo mediante el módulo nativo de filesystem y devuelve su contenido como string.

```rsts
import { readFileSync } from "rsts:fs";

const readme: string = readFileSync("README.md", "utf8");
console.log(readme);
```

## Firma

```typescript
readFileSync(path: string, encoding: string): string
```

`encoding` acepta `"utf8"` y `"utf-8"`.

::: danger Falla de runtime
Si el archivo no puede leerse, el programa generado escribe el error de filesystem en stderr y termina con status distinto de cero.
:::

## Con tipos explícitos

```rsts
import { readFileSync } from "rsts:fs";

const path: string = "config.json";
const contents: string = readFileSync(path, "utf8");

console.log(contents);
```
