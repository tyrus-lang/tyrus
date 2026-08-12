---
title: encodeUtf8 / decodeUtf8
description: Codificación y decodificación UTF-8 a través de tyrus:crypto.
---

# encodeUtf8 / decodeUtf8

`encodeUtf8` convierte una string en bytes UTF-8. `decodeUtf8` convierte bytes UTF-8 de vuelta a una string y rechaza secuencias inválidas con `ERR_CRYPTO_INVALID_UTF8`.

```tyrus
import { encodeUtf8, decodeUtf8 } from "tyrus:crypto";

const bytes: u8[] = encodeUtf8("hello world");
const text: string = decodeUtf8(bytes);
```

## Firmas

<SignatureBlock>encodeUtf8(s: string): u8[]</SignatureBlock>

<SignatureBlock>decodeUtf8(bytes: u8[]): string</SignatureBlock>

::: warning Límite de entrada
Las entradas generales de crypto están limitadas a 64 MiB.
:::
