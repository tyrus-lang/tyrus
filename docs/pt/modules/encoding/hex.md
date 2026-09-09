---
title: Hexadecimal
description: Codificação hexadecimal de bytes em minúsculas e decodificação estrita.
---

# Hexadecimal

<SignatureBlock>hex.encode(bytes: u8[]): string</SignatureBlock>

<SignatureBlock>hex.decode(text: string): u8[] throws EncodingError</SignatureBlock>

Importe `hex` de `tyrus:encoding`. `encode(bytes)` produz a representação hexadecimal canônica em minúsculas do array de bytes, sem prefixo `0x`. `decode(text)` aceita somente pares completos de dígitos ASCII hexadecimais; comprimento ímpar, prefixo `0x`, espaços e caracteres inválidos lançam `EncodingError`. O decoder aceita somente o alfabeto canônico em minúsculas, portanto dígitos em maiúsculas são rejeitados em vez de normalizados silenciosamente.

```tyrus
import { hex } from "tyrus:encoding";

const bytes: u8[] = [0xde, 0xad, 0xbe, 0xef];
const encoded: string = hex.encode(bytes);
const decoded: u8[] = hex.decode(encoded);

print(encoded); // deadbeef
print(decoded); // [222, 173, 190, 239]
```

Cada par de dígitos hexadecimais nomeia exatamente um byte, então o resultado não carrega endianness: é a grafia direta em base 16 de um array de bytes.