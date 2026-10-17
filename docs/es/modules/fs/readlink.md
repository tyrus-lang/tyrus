---
title: readlink
description: Lee el destino de un enlace simbólico.
---

# readlink

Devuelve la ruta de destino a la que apunta un enlace simbólico. Si la ruta no es un enlace simbólico o no se puede leer, devuelve una cadena vacía (no se produce ningún error).

<SignatureBlock label="Firma">readlink(path: string): string</SignatureBlock>

## Ejemplo

<!-- @include: ../../../.fragments/modules/fs/readlink/example.md -->
