---
title: exists
description: Verifica si una ruta existe mediante el módulo nativo tyrus:fs.
---

# exists

`exists` verifica si una ruta existe en el sistema de archivos y devuelve un `boolean`. A diferencia de otras funciones de `fs`, `exists` nunca lanza — devuelve `false` para cualquier error (archivo inexistente, permiso denegado, etc).

<!-- @include: ../../../.fragments/modules/fs/exists/basic-usage.md -->

## Firma

<SignatureBlock>exists(path: string): boolean</SignatureBlock>

## Observaciones

`exists` es la única función `fs` que no lanza. Úsela para proteger otras llamadas cuando desea evitar `try`/`catch`:

<!-- @include: ../../../.fragments/modules/fs/exists/with-explicit-types.md -->
