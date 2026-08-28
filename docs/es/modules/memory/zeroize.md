---
title: zeroize
description: Borra y libera strings y bytes sensibles.
---

# zeroize

<SignatureBlock>zeroize(value: string): void throws MemoryError</SignatureBlock>

<SignatureBlock>zeroize(value: u8[]): void throws MemoryError</SignatureBlock>

`zeroize(value)` consume un `string` o `u8[]` local. Sobrescribe la asignación con ceros mediante escrituras volátiles, coloca una barrera de compilador después de las escrituras y libera la asignación. El binding no puede usarse después.

Los strings dinámicos deben tener exactamente una referencia viva. Los literales de string, préstamos y strings compartidos se rechazan con `MemoryError`, porque borrarlos escribiría almacenamiento de solo lectura o mutaría datos todavía visibles mediante otro valor.

```tyrus
import { MemoryError, zeroize } from "tyrus:memory";

function eraseToken(): void throws MemoryError {
    let token: string = readToken();
    zeroize(token);
}

function main(): void {
    try {
        eraseToken();
    } catch (error: MemoryError) {
        print(error.code); // ERR_MEMORY_NOT_OWNED or ERR_MEMORY_SHARED_VALUE
    }
}
```
