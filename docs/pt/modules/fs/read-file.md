---
title: readFileSync
description: Leia arquivos UTF-8 pelo módulo nativo rsts:fs.
---

# readFileSync

`readFileSync` lê um arquivo pelo módulo nativo de filesystem e retorna seu conteúdo como string.

```rsts
import { readFileSync } from "rsts:fs";

const readme: string = readFileSync("README.md", "utf8");
console.log(readme);
```

## Assinatura

```typescript
readFileSync(path: string, encoding: string): string
```

`encoding` aceita `"utf8"` e `"utf-8"`.

::: danger Falha de runtime
Se o arquivo não puder ser lido, o programa gerado escreve o erro de filesystem em stderr e encerra com status diferente de zero.
:::

## Com tipos explícitos

```rsts
import { readFileSync } from "rsts:fs";

const path: string = "config.json";
const contents: string = readFileSync(path, "utf8");

console.log(contents);
```
