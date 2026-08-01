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
| `platform` | `() => OsPlatform` | La plataforma objetivo: `OsPlatform.Linux`, `.MacOS`, `.Windows`, o `.Other`. |
| `arch` | `() => OsArch` | La arquitectura de CPU objetivo: `OsArch.X86_64`, `.Aarch64`, `.X86`, `.Arm`, o `.Other`. |
| `EOL` | `string` | La constante nativa de fin de línea: `"\r\n"` en Windows, `"\n"` en los demás. |
| `hostname` | `() => string` | El hostname de red de la máquina. |
| `release` | `() => string` | La versión de release/build del kernel (ej.: `"6.8.0-generic"`). |
| `systemName` | `() => string` | El nombre del sistema al estilo POSIX (`uname -s`): `"Linux"`, `"Darwin"`, o `"Windows"`. |
| `locale` | `() => string` | El código de locale actual (ej.: `"en-US"`, `"pt-BR"`). |
| `language` | `() => string` | El subtag de idioma del locale actual (ej.: `"en"`, `"pt"`). |

`platform()` y `arch()` reflejan el objetivo para el cual se compiló este binario, no una suposición en tiempo de ejecución. `systemName()` deliberadamente no es el nombre de la distribución Linux que `release`/`hostname` podrían sugerir — es el nombre POSIX del propio kernel, equivalente al `os.type()` de Node.

::: tip Los valores no resueltos nunca abortan el programa
`hostname()`, `release()`, y `systemName()` recurren a `"unknown"` si el sistema operativo no reporta un valor. `locale()` y `language()` recurren a `"und"` — el subtag estándar de "locale indeterminado" — si el locale reportado por el SO no puede leerse. Ninguna de estas funciones puede fallar el programa como lo haría un error de filesystem.
:::

`EOL` es una constante nativa, no una llamada a función: se resuelve a un valor fijo cuando el propio compilador fue construido, así que referenciarla nunca implica una consulta en tiempo de ejecución.

## Ejemplo

<!-- @include: ../../../.fragments/modules/os/example.md -->
