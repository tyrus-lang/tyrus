---
title: glob
description: Encuentra archivos que coinciden con un patrón glob.
---

# glob

Compara nombres de archivos y directorios con un patrón glob. El patrón se resuelve automáticamente antes de comparar. Admite `*` (coincide con cualquier carácter excepto `/`) y `**` (coincide con cualquier cantidad de directorios).

<SignatureBlock label="Firma">glob(pattern: string): string[]</SignatureBlock>

## Ejemplo

<!-- @include: ../../../.fragments/modules/fs/glob/example.md -->
