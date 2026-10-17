---
title: metadata
description: Obtiene metadatos detallados de archivos.
---

# metadata

Devuelve metadatos detallados de un archivo o directorio. A diferencia de `stat`, esta función sigue los enlaces simbólicos y devuelve `Err(FsError)` si falla.

<SignatureBlock label="Firma">metadata(path: string): Result&lt;Metadata, FsError&gt;</SignatureBlock>

## Campos

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `size` | `u64` | Tamaño del archivo en bytes. |
| `isFile` | `boolean` | `true` si la ruta es un archivo. |
| `isDirectory` | `boolean` | `true` si la ruta es un directorio. |
| `isSymlink` | `boolean` | `true` si la ruta es un enlace simbólico. |
| `modified` | `u64` | Hora de la última modificación (segundos desde la época Unix). |
| `created` | `u64` | Hora de creación (segundos desde la época Unix). |
| `accessed` | `u64` | Hora del último acceso (segundos desde la época Unix). |
| `permissions` | `u32` | Bits de permisos del archivo. |
| `uid` | `u32` | ID de usuario del propietario del archivo. |
| `gid` | `u32` | ID del grupo propietario del archivo. |
| `mode` | `u32` | Tipo de archivo y modo de permisos. |

## Tratamiento de errores

<!-- @include: ../../../.fragments/modules/fs/metadata/error-handling.md -->
