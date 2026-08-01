---
title: tyrus:os
description: Identificación multiplataforma del sistema operativo respaldada por el runtime de tyrus.
---

# tyrus:os

`tyrus:os` expone información multiplataforma sobre el sistema operativo en el que se ejecuta el binario compilado: plataforma, arquitectura, hostname, versión del kernel, locale y la constante de fin de línea. Es de solo lectura y puramente informativo — la información a nivel de proceso (`pid`, `cwd()`, `memoryUsage()`, etc.) vive en el global integrado `process`, documentado en [Variables de Entorno](../../docs/environment.md).

## Imports

<!-- @include: ../../../.fragments/modules/os/imports.md -->

## Funciones y Constantes

| Export | Firma | Propósito |
|--------|-------|-----------|
| [`platform`](./platform.md) | `() => OsPlatform` | La plataforma objetivo. |
| [`arch`](./arch.md) | `() => OsArch` | La arquitectura de CPU objetivo. |
| [`EOL`](./eol.md) | `string` | La constante nativa de fin de línea. |
| [`hostname`](./hostname.md) | `() => string` | El hostname de red de la máquina. |
| [`release`](./release.md) | `() => string` | La versión de release/build del kernel. |
| [`systemName`](./system-name.md) | `() => string` | El nombre del sistema al estilo POSIX (`uname -s`). |
| [`locale`](./locale.md) | `() => string` | El código de locale actual. |
| [`language`](./language.md) | `() => string` | El subtag de idioma del locale actual. |

Consulta [`OsPlatform` y `OsArch`](./types.md) para los miembros de los enums que devuelven `platform()`/`arch()`.

::: tip Los valores no resueltos nunca abortan el programa
`hostname()`, `release()`, y `systemName()` recurren a `"unknown"` si el sistema operativo no reporta un valor. `locale()` y `language()` recurren a `"und"` — el subtag estándar de "locale indeterminado" — si el locale reportado por el SO no puede leerse. Ninguna de estas funciones puede fallar el programa como lo haría un error de filesystem.
:::

## Ejemplo

<!-- @include: ../../../.fragments/modules/os/example.md -->
