---
title: tyrus:fs
description: APIs síncronas nativas de filesystem basadas en el runtime de tyrus.
---

# tyrus:fs

`tyrus:fs` expone operaciones nativas de filesystem basadas en Rust `std::fs`. Hoy es síncrono por diseño, lo que simplifica scripts, generadores de proyecto y herramientas CLI.

## Imports

<!-- @include: ../../../.fragments/modules/fs/imports.md -->

## Funciones

| Función | Firma | Finalidad |
|---------|-------|-----------|
| [`readFileSync`](./read-file.md) | `(path: string, encoding: string) => string` | Lee un archivo UTF-8 como string. |
| [`writeFileSync`](./write-file.md) | `(path: string, data: string, encoding?: string) => void` | Escribe una string en un archivo. |

::: warning Los errores de archivo abortan el programa
Las fallas de filesystem hoy son fallas de runtime. Imprimen un error en stderr y terminan con status distinto de cero.
:::

## Rutas multiplataforma

Toda ruta pasada a `readFileSync`/`writeFileSync` se resuelve de forma transparente antes de llegar al sistema operativo, sin exigir ningún import de módulo `path`:

- **Separadores**: una barra invertida escrita al estilo Windows (`"data\\file.txt"`) se normaliza a barra normal en Linux/macOS. El propio Windows ya acepta nativamente ambas formas, así que ahí no cambia nada.
- **Segmentos relativos**: `./` y `../` se resuelven contra el directorio de trabajo actual — `sub/../file.txt` y `file.txt` apuntan al mismo lugar, y ninguno de los dos exige que `sub` exista de verdad en el disco.

Esta es una resolución **léxica** — la misma semántica de `path.resolve` de Node — no una canonicalización de sistema de archivos: nunca toca el sistema de archivos y nunca exige que la ruta ya exista. Exigir existencia rompería toda llamada que crea un archivo nuevo, que es el caso común de `writeFileSync`.

## Ejemplo

<!-- @include: ../../../.fragments/modules/fs/example.md -->
