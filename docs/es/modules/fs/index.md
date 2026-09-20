---
title: tyrus:fs
description: APIs nativas de filesystem con soporte async, respaldadas por el runtime de tyrus.
---

# tyrus:fs

`tyrus:fs` expone operaciones nativas de filesystem basadas en Rust `std::fs`. Proporciona variantes síncronas y asíncronas con `FsError` recuperable.

## Imports

<!-- @include: ../../../.fragments/modules/fs/imports.md -->

## Funciones

| Función | Firma | Finalidad |
|---------|-------|-----------|
| [`readFile`](./read-file.md) | `(path: string) => Promise<string>` | Lee un archivo UTF-8 de forma asíncrona. |
| [`readFileStream`](./read-file-stream.md) | `(path: string) => ReadableStream<u8[]>` | Lee chunks binarios limitados progresivamente. |
| [`readFileSync`](./read-file-sync.md) | `(path: string) => string` | Lee un archivo UTF-8 de forma síncrona. |
| [`writeFile`](./write-file.md) | `(path: string, data: string) => Promise<void>` | Escribe una string en un archivo de forma asíncrona. |
| [`writeFileStream`](./write-file-stream.md) | `(path: string) => WritableStream<u8[]>` | Escribe chunks binarios limitados progresivamente. |
| [`writeFileSync`](./write-file-sync.md) | `(path: string, data: string) => void` | Escribe una string en un archivo de forma síncrona. |
| [`exists`](./exists.md) | `(path: string) => boolean` | Verifica si una ruta existe. |
| [`appendFile`](./append-file.md) | `(path: string, data: string) => Promise<void>` | Añade datos a un archivo de forma asíncrona. |
| [`readdir`](./readdir.md) | `(path: string, options?: ReaddirOptions) => DirEntry[]` | Lee entradas de un directorio. |
| [`mkdir`](./mkdir.md) | `(path: string) => void` | Crea un directorio. |
| [`rm`](./rm.md) | `(path: string, options?: RmOptions) => void` | Elimina un archivo o directorio. |
| [`cp`](./cp.md) | `(src: string, dest: string, options?: CpOptions) => void` | Copia un archivo o directorio. |
| [`mv`](./mv.md) | `(src: string, dest: string) => void` | Mueve un archivo o directorio. |
| [`removeAll`](./remove-all.md) | `(path: string) => void` | Elimina recursivamente un directorio. |
| [`stat`](./stat.md) | `(path: string) => FileStats` | Obtiene estadísticas del archivo. |
| [`metadata`](./metadata.md) | `(path: string) => Metadata` | Obtiene metadatos detallados. |
| [`diskUsage`](./disk-usage.md) | `(path: string) => DiskUsage` | Obtiene información de uso de disco. |
| [`mime`](./mime.md) | `(path: string) => string?` | Obtiene el tipo MIME de la extensión. |
| [`chmod`](./chmod.md) | `(path: string, mode: FileMode) => void` | Cambia permisos del archivo. |
| [`chown`](./chown.md) | `(path: string, uid: u32, gid: u32) => void` | Cambia la propiedad del archivo. |
| [`readlink`](./readlink.md) | `(path: string) => string` | Lee el objetivo de un enlace simbólico. |
| [`symlink`](./symlink.md) | `(original: string, link: string) => void` | Crea un enlace simbólico. |
| [`hardLink`](./hard-link.md) | `(original: string, link: string) => void` | Crea un enlace duro. |
| [`canonicalize`](./canonicalize.md) | `(path: string) => string` | Resuelve a una ruta absoluta. |
| [`glob`](./glob.md) | `(pattern: string) => string[]` | Encuentra archivos por patrón glob. |
| [`search`](./search.md) | `(pattern: string, options?: SearchOptions) => string[]` | Busca archivos por patrón. |
| [`diff`](./diff.md) | `(path1: string, path2: string) => DiffResult` | Compara dos archivos o directorios. |
| [`atomicWrite`](./atomic-write.md) | `(path: string, data: string) => void` | Escribe de forma atómica. |
| [`tempDir`](./temp-dir.md) | `() => TempDir` | Devuelve el directorio temporal. |
| [`tempFile`](./temp-file.md) | `() => string` | Crea un archivo temporal. |
| [`watch`](./watch.md) | `(path: string) => FSWatcher` | Comienza a observar un archivo o directorio. |

::: warning Errores recuperables
`readFile`, `readFileStream`, `readFileSync`, `writeFile`, `writeFileStream`, `writeFileSync`, `appendFile`, `readdir`, `mkdir`, `rm`, `cp`, `mv`, `removeAll`, `metadata`, `diskUsage`, `chmod`, `chown`, `canonicalize`, `search`, `diff`, `atomicWrite`, `tempFile` y `watch` lanzan un `FsError` en caso de fallo. El error tiene un campo `code` estable (ej: `ERR_FS_NOT_FOUND`) y un `message` legible. Trátelos con `try`/`catch` o declare `throws FsError` en la función que los contiene.
:::

## Rutas multiplataforma

Toda ruta pasada a cualquier función `fs` se resuelve de forma transparente antes de llegar al sistema operativo, sin exigir ningún import de módulo `path`:

- **Separadores**: una barra invertida escrita al estilo Windows (`"data\\file.txt"`) se normaliza a barra normal en Linux/macOS. El propio Windows ya acepta nativamente ambas formas, así que ahí no cambia nada.
- **Segmentos relativos**: `./` y `../` se resuelven contra el directorio de trabajo actual, `sub/../file.txt` y `file.txt` apuntan al mismo lugar, y ninguno de los dos exige que `sub` exista de verdad en el disco.

Esta es una resolución **léxica**, la misma semántica de `path.resolve` de Node, no una canonicalización de sistema de archivos: nunca toca el sistema de archivos y nunca exige que la ruta ya exista. Exigir existencia rompería toda llamada que crea un archivo nuevo, que es el caso común de `writeFileSync`.

## Ejemplo

<!-- @include: ../../../.fragments/modules/fs/example.md -->
