---
title: arch
description: Identifica la arquitectura de CPU objetivo mediante el módulo nativo tyrus:os.
---

# arch

`arch` devuelve la arquitectura de CPU objetivo como un enum nativo `OsArch`. Refleja el objetivo para el cual se compiló este binario, no una suposición en tiempo de ejecución.

<!-- @include: ../../../.fragments/modules/os/usage-arch.md -->

## Firma

```tyrus
arch(): OsArch
```

Consulta [Interfaces y Enums](./types.md) para la lista completa de miembros de `OsArch`.
