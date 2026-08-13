---
title: watch
description: Observa un directorio por cambios.
---

# watch

Comienza a observar un archivo o directorio por cambios en el sistema de archivos. Devuelve un manejador `FSWatcher` que se puede usar para dejar de observar.

## FSWatcher

El tipo `FSWatcher` tiene un único método:

- `close(): void` — deja de observar y libera todos los recursos.

<SignatureBlock>watch(path: string): FSWatcher throws FsError</SignatureBlock>

## Ejemplo

```tyrus
import { watch } from "tyrus:fs";

const watcher = watch("./logs");
// ... file changes happen here ...
watcher.close();
```
