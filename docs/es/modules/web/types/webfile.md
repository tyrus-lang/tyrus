---
title: Tipo WebFile
description: Un archivo que el visitante eligió o soltó en la página.
---

# WebFile

Un archivo que el visitante eligió en un `<input type="file">` o soltó en la página, leído de `files` de [`EventTarget`](./eventtarget.md) o de [`DataTransfer`](./datatransfer.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `name` | `string` | Nombre del archivo, sin la carpeta. |
| `type` | `string` | Tipo de medio, como `"image/png"`, o una cadena vacía cuando se desconoce. |
| `size` | `i64` | Tamaño en bytes. |
| `lastModified` | `i64` | Último cambio, en milisegundos desde 1970. |

<!-- @include: ../../../../.fragments/modules/web/types/webfile.md -->
