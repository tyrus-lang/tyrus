---
title: MemoryError
description: Recoverable secure-erasure failures.
---

# MemoryError

<SignatureBlock>interface MemoryError { readonly code: string; readonly message: string; }</SignatureBlock>

`MemoryError` has stable `code` and readable `message` fields. `zeroize` can throw `ERR_MEMORY_NOT_OWNED`, `ERR_MEMORY_SHARED_VALUE`, or `ERR_MEMORY_INVALID_VALUE`.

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
