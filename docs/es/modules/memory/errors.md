---
title: MemoryError
description: Fallos recuperables de borrado seguro.
---

# MemoryError

<SignatureBlock>interface MemoryError { readonly code: string; readonly message: string; }</SignatureBlock>

`MemoryError` tiene los campos estables `code` y `message` legible. `zeroize` puede lanzar `ERR_MEMORY_NOT_OWNED`, `ERR_MEMORY_SHARED_VALUE` o `ERR_MEMORY_INVALID_VALUE`.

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
