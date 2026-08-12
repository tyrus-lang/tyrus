---
title: encodeUtf8 / decodeUtf8
description: Codificação e decodificação UTF-8 através de tyrus:crypto.
---

# encodeUtf8 / decodeUtf8

`encodeUtf8` converte uma string em bytes UTF-8. `decodeUtf8` converte bytes UTF-8 de volta para uma string e rejeita sequências inválidas com `ERR_CRYPTO_INVALID_UTF8`.

```tyrus
import { encodeUtf8, decodeUtf8 } from "tyrus:crypto";

const bytes: u8[] = encodeUtf8("hello world");
const text: string = decodeUtf8(bytes);
```

## Assinaturas

<SignatureBlock>encodeUtf8(s: string): u8[]</SignatureBlock>

<SignatureBlock>decodeUtf8(bytes: u8[]): string</SignatureBlock>

::: warning Limite de entrada
Entradas gerais de crypto são limitadas a 64 MiB.
:::
