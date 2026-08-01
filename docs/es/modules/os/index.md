---
title: tyrus:os
description: Identificación multiplataforma del sistema operativo respaldada por el runtime de tyrus.
---

# tyrus:os

`tyrus:os` expone información multiplataforma sobre el sistema operativo en el que se ejecuta el binario compilado: plataforma, arquitectura, hostname, versión del kernel, locale, la constante de fin de línea, el usuario activo y directorios estándar. Es de solo lectura y puramente informativo — la información a nivel de proceso (`pid`, `cwd()`, `memoryUsage()`, etc.) vive en el global integrado `process`, documentado en [Variables de Entorno](../../docs/environment.md).

## Imports

<!-- @include: ../../../.fragments/modules/os/imports.md -->

## Identificación del Sistema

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

## Usuario y Directorios

| Export | Firma | Propósito |
|--------|-------|-----------|
| [`userInfo`](./user-info.md) | `() => UserInfo` | Login, directorio home y shell en una sola llamada. |
| [`userName`](./user-name.md) | `() => string` | El nombre de login. |
| [`whoami`](./whoami.md) | `() => string?` | El nombre real (GECOS), no el login. |
| [`homeDir`](./home-dir.md) | `() => string` | El directorio home del usuario. |
| [`cacheDir`](./cache-dir.md) | `() => string` | El directorio de caché del usuario. |
| [`configDir`](./config-dir.md) | `() => string` | El directorio de configuración del usuario. |
| [`dataDir`](./data-dir.md) | `() => string` | El directorio de datos del usuario. |
| [`tempDir`](./temp-dir.md) | `() => string` | El directorio temporal del sistema. |
| [`desktopDir`](./desktop-dir.md) | `() => string?` | El directorio de escritorio, si existe. |
| [`documentsDir`](./documents-dir.md) | `() => string?` | El directorio de documentos, si existe. |
| [`appDataDir`](./app-data-dir.md) | `(app: string) => string` | Un subdirectorio específico de aplicación dentro de `dataDir`. |

Consulta [Interfaces y Enums](./types.md) para la forma de `OsPlatform`, `OsArch`, y `UserInfo`.

::: tip Los valores no resueltos nunca abortan el programa
`hostname()`, `release()`, `systemName()`, `userName()`, y cada función de directorio recurren a `"unknown"` o una cadena vacía si el sistema operativo no reporta un valor. `locale()` y `language()` recurren a `"und"` — el subtag estándar de "locale indeterminado". `whoami()`, `desktopDir()`, y `documentsDir()` devuelven `string?` porque la ausencia es un resultado normal (un sistema headless, una cuenta sin nombre real configurado) — ninguna de estas funciones puede fallar el programa como lo haría un error de filesystem.
:::

## Ejemplo

<!-- @include: ../../../.fragments/modules/os/example.md -->
