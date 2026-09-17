---
title: MemoryError
description: Fallos recuperables de borrado seguro.
---

# MemoryError

<SignatureBlock>interface MemoryError { readonly code: string; readonly message: string; }</SignatureBlock>

`MemoryError` tiene los campos estables `code` y `message` legible. `zeroize` puede lanzar `ERR_MEMORY_NOT_OWNED`, `ERR_MEMORY_SHARED_VALUE` o `ERR_MEMORY_INVALID_VALUE`.

<!-- @include: ../../../.fragments/modules/memory/errors/memoryerror.md -->
