---
title: writeFileSync
description: Escreva arquivos UTF-8 pelo módulo nativo tyrus:fs.
---

# writeFileSync

`writeFileSync` escreve dados string em um arquivo pelo módulo nativo de filesystem.

```tyrus
import { writeFileSync } from "tyrus:fs";

writeFileSync("message.txt", "hello from tyrus", "utf8");
```

## Assinatura

```tyrus
writeFileSync(path: string, data: string, encoding: string): void
```

O argumento `encoding` é obrigatório e aceita `"utf8"` e `"utf-8"`.

::: warning Mantenha stdout limpo
Use escrita de arquivos para artefatos e `console.log` para saída normal do programa. Erros de filesystem em runtime são escritos em stderr.
:::

## Copiar um arquivo

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

const source: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", source, "utf8");
```
