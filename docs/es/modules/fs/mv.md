---
title: mv
description: Mueve (renombra) un archivo o directorio.
---

# mv

Mueve (renombra) un archivo o directorio de `src` a `dest`. La operación lo renombra dentro del mismo sistema de archivos; entre dispositivos, el archivo se copia y luego se elimina.

<SignatureBlock label="Firma">mv(src: string, dest: string): Result&lt;void, FsError&gt;</SignatureBlock>

La operación devuelve `Err(FsError)` si falla; inspecciónela con `match` o propáguela con `?`.

## Ejemplo

<!-- @include: ../../../.fragments/modules/fs/mv/basic-usage.md -->
