---
title: MemoryError
description: Falhas recuperáveis de apagamento seguro.
---

# MemoryError

<SignatureBlock>interface MemoryError { readonly code: string; readonly message: string; }</SignatureBlock>

`MemoryError` é um `Error`: um `catch (error)` sem anotação o recebe, e `error is MemoryError` estreita o binding para ele, com todos os campos de `MemoryError`.

`MemoryError` possui os campos estáveis `code` e `message` legível. `zeroize` pode lançar `ERR_MEMORY_NOT_OWNED`, `ERR_MEMORY_SHARED_VALUE` ou `ERR_MEMORY_INVALID_VALUE`.

```tyrus
import { MemoryError, zeroize } from "tyrus:memory";

function main(): void {
    const literal = "api-key";
    try {
        zeroize(literal);
    } catch (error: MemoryError) {
        print(error.code); // ERR_MEMORY_NOT_OWNED
    }
}
```
