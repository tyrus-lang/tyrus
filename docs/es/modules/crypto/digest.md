---
title: digest
description: Funciones de hash criptográfico a través de tyrus:crypto.
---

# digest

El namespace `digest` proporciona hashing de uso único e incremental.

```tyrus
import { digest } from "tyrus:crypto";
import { utf8 } from "tyrus:encoding";

const data: u8[] = utf8.encode("hello world");
const hash: u8[] = digest.sha256(data);
```

## Funciones

| Función | Firma |
|---------|-------|
| `digest.sha256` | `(string \| u8[]) => u8[]` |
| `digest.sha384` | `(string \| u8[]) => u8[]` |
| `digest.sha512` | `(string \| u8[]) => u8[]` |
| `digest.md5` | `(string \| u8[]) => u8[]` |
| `digest.create` | `(string) => DigestStream` |

::: danger ATENCIÓN
`digest.md5` existe solo para checksums de compatibilidad; MD5 tiene colisiones conocidas y no debe proteger contraseñas, firmas, certificados ni integridad sensible a la seguridad.
:::

## DigestStream

`digest.create("sha256" | "sha384" | "sha512")` devuelve un `DigestStream` para hashing incremental:

| Método | Firma | Descripción |
|--------|-------|-------------|
| `update` | `(string \| u8[]) => DigestStream` | Alimenta datos, devuelve self |
| `digest` | `() => u8[]` | Finaliza y devuelve hash |
| `reset` | `() => DigestStream` | Resetea estado, devuelve self |
| `dispose` | `() => void` | Liberación anticipada determinista |

El handle nativo se libera automáticamente al final de su ámbito léxico; `dispose()` permite la liberación anticipada determinista y debe llamarse como máximo una vez. Los algoritmos desconocidos se rechazan con `ERR_CRYPTO_DIGEST_ALGORITHM`.

```tyrus
import { digest } from "tyrus:crypto";
import { utf8 } from "tyrus:encoding";

const stream: DigestStream = digest.create("sha256");
stream.update(utf8.encode("hello "));
stream.update(utf8.encode("world"));
const hash: u8[] = stream.digest();
```
