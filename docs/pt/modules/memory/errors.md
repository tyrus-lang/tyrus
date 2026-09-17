---
title: MemoryError
description: Falhas recuperáveis de apagamento seguro.
---

# MemoryError

<SignatureBlock>interface MemoryError { readonly code: string; readonly message: string; }</SignatureBlock>

`MemoryError` possui os campos estáveis `code` e `message` legível. `zeroize` pode lançar `ERR_MEMORY_NOT_OWNED`, `ERR_MEMORY_SHARED_VALUE` ou `ERR_MEMORY_INVALID_VALUE`.

<!-- @include: ../../../.fragments/modules/memory/errors/memoryerror.md -->
