---
title: watch
description: Observa um diretório por mudanças.
---

# watch

<SignatureBlock>watch(path: string): FSWatcher throws FsError</SignatureBlock>

Começa a observar um arquivo ou diretório por mudanças no sistema de arquivos. Retorna um manipulador `FSWatcher` que pode ser usado para parar de observar.

## FSWatcher

O tipo `FSWatcher` tem um único método:

- `close(): void` — para de observar e libera todos os recursos.

## Exemplo

```tyrus
import { watch } from "tyrus:fs";

const watcher = watch("./logs");
// ... file changes happen here ...
watcher.close();
```
