---
title: writeFileSync
description: Escreva arquivos UTF-8 pelo módulo nativo rsts:fs.
---

# writeFileSync

`writeFileSync` escreve dados string em um arquivo pelo módulo nativo de filesystem.

```rsts
import { writeFileSync } from "rsts:fs";

writeFileSync("message.txt", "hello from rsts", "utf8");
```

## Assinatura

```typescript
writeFileSync(path: string, data: string, encoding?: string): void
```

O argumento opcional `encoding` aceita `"utf8"` e `"utf-8"`. Quando omitido, UTF-8 é usado.

::: warning Mantenha stdout limpo
Use escrita de arquivos para artefatos e `console.log` para saída normal do programa. Erros de filesystem em runtime são escritos em stderr.
:::

## Copiar um arquivo

```rsts
import { readFileSync, writeFileSync } from "rsts:fs";

const source: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", source, "utf8");
```
