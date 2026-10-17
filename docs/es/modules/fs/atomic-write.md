---
title: atomicWrite
description: Escribe un archivo de forma atómica.
---

# atomicWrite

Escribe datos en un archivo de forma atómica: primero en un archivo temporal y luego lo renombra a la ruta de destino. Así se evitan escrituras parciales en caso de fallo.

<SignatureBlock label="Firma">atomicWrite(path: string, data: string): Result&lt;void, FsError&gt;</SignatureBlock>

## Ejemplo

<!-- @include: ../../../.fragments/modules/fs/atomic-write/example.md -->
