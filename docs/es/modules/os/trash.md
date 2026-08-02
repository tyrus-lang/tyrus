---
title: trash
description: Mueve una ruta a la papelera de la plataforma mediante el módulo nativo tyrus:os.
---

# trash

`trash` mueve `path` a la papelera de la plataforma — recuperable, a diferencia de eliminarlo directamente.

<!-- @include: ../../../.fragments/modules/os/usage-trash.md -->

## Firma

```tyrus
trash(path: string): void throws OsError
```

Lanza `OsError` (`code: "ERR_OS_TRASH_FAILED"`) si `path` no existe o no se puede mover a la papelera. Consulta [Interfaces y Enums](./types.md) para los campos de `OsError`.
