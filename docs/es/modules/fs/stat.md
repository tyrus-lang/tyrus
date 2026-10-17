---
title: stat
description: Obtiene estadísticas de un archivo.
---

# stat

Devuelve estadísticas de un archivo o directorio. Si la ruta no existe o no se puede acceder a ella, devuelve una struct `FileStats` con valores cero (no se produce ningún error).

<SignatureBlock label="Firma">stat(path: string): FileStats</SignatureBlock>

## Campos

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `size` | `u64` | Tamaño del archivo en bytes. |
| `isFile` | `boolean` | `true` si la ruta es un archivo. |
| `isDirectory` | `boolean` | `true` si la ruta es un directorio. |
| `isSymlink` | `boolean` | `true` si la ruta es un enlace simbólico. |
| `modified` | `u64` | Hora de la última modificación (segundos desde la época Unix). |
| `created` | `u64` | Hora de creación (segundos desde la época Unix). |
| `permissions` | `u32` | Bits de permisos del archivo. |

## Ejemplo

<!-- @include: ../../../.fragments/modules/fs/stat/example.md -->
