---
title: unpack
description: Extrae de forma segura un archivo ZIP, TAR o TAR.GZ en un directorio.
---

# unpack

`unpack` extrae un archivo ZIP, TAR o TAR.GZ en un directorio de destino y lo crea cuando no existe. El formato se identifica por el contenido, nunca por el nombre del archivo.

<SignatureBlock>unpack(archive: string, destination: string, options?: UnpackOptions): Promise&lt;ArchiveSummary&gt; throws ArchiveError</SignatureBlock>

## Ejemplo mínimo

<!-- @include: ../../../.fragments/modules/archive/unpack/minimal.md -->

## Todas las opciones

<!-- @include: ../../../.fragments/modules/archive/unpack/maximal.md -->

| Opción | Tipo | Por defecto | Efecto |
|--------|------|---------|--------|
| `overwrite` | `boolean` | `false` | Reemplaza archivos que ya existen en el destino. Los directorios y enlaces nunca se reemplazan. |
| `stripComponents` | `u32` | `0` | Elimina esa cantidad de componentes iniciales de la ruta de cada entrada; las entradas que quedan vacías se omiten. |
| `maxEntries` | `u64` | `100000` | Rechaza archivos con más entradas. |
| `maxBytes` | `u64` | `4 GiB` | Rechaza la extracción que escribiría más bytes, contados a medida que se escriben. |
| `maxRatio` | `u32` | `200` | Rechaza una entrada ZIP que se expande más de esa cantidad de veces su tamaño comprimido, una vez escrito más de 1 MiB. |

Los límites pueden aumentarse, pero nunca desactivarse: `0` rechaza con `ERR_ARCHIVE_INVALID_OPTION`.

## Seguridad

- Todo nombre de entrada se valida antes de crear cualquier cosa: se rechazan rutas absolutas, componentes `..`, prefijos de unidad, barras invertidas y nombres que alguna plataforma no puede crear, como `CON` o nombres que terminan en punto.
- Las escrituras permanecen dentro del destino incluso cuando ya contiene un enlace simbólico: la extracción nunca atraviesa un enlace.
- Los enlaces simbólicos, enlaces duros, dispositivos y otras entradas especiales se rechazan en lugar de recrearse.
- Dos entradas que resultan en la misma ruta, incluidos los nombres que solo difieren en mayúsculas o en la normalización Unicode, se rechazan.
- Cada archivo se escribe con un nombre temporal y se renombra al terminar, y ante cualquier falla se eliminan los archivos y directorios creados por esta llamada. El contenido que ya existía en el destino queda intacto.
- Los archivos extraídos nunca reciben bits de permiso especiales; solo se conserva el permiso de ejecución del propietario, para que los programas extraídos sigan siendo ejecutables.

## Manejo de errores

::: danger error
<!-- @include: ../../../.fragments/modules/archive/unpack/error-handling.md -->
:::
