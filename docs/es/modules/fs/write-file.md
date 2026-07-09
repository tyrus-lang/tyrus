---
title: writeFileSync
description: Escribe archivos UTF-8 mediante el módulo nativo rsts:fs.
---

# writeFileSync

`writeFileSync` escribe datos string en un archivo mediante el módulo nativo de filesystem.

```rsts
import { writeFileSync } from "rsts:fs";

writeFileSync("message.txt", "hello from rsts", "utf8");
```

## Firma

```typescript
writeFileSync(path: string, data: string, encoding?: string): void
```

El argumento opcional `encoding` acepta `"utf8"` y `"utf-8"`. Cuando se omite, se usa UTF-8.

::: warning Mantén stdout limpio
Usa escritura de archivos para artefactos y `console.log` para salida normal del programa. Los errores de filesystem en runtime se escriben en stderr.
:::

## Copiar un archivo

```rsts
import { readFileSync, writeFileSync } from "rsts:fs";

const source: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", source, "utf8");
```
