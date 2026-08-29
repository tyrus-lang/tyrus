---
title: UTF-8
description: Conversão de bytes UTF-8.
---

# UTF-8

<SignatureBlock>utf8.encode(text: string): u8[]</SignatureBlock>

<SignatureBlock>utf8.decode(bytes: u8[]): string throws EncodingError</SignatureBlock>

<SignatureBlock>utf8.decodeLossy(bytes: u8[]): string</SignatureBlock>

Importe `utf8` de `tyrus:encoding`. `encode(text)` retorna os bytes UTF-8 de uma string. `decode(bytes)` aceita somente UTF-8 bem-formado e lança `EncodingError` nos demais casos. `decodeLossy(bytes)` substitui cada sequência inválida por U+FFFD.

```tyrus
import { utf8 } from "tyrus:encoding";

const bytes: u8[] = utf8.encode("hello 🌍");
const malformed: u8[] = [255];

print(utf8.decode(bytes)); // hello 🌍
print(utf8.decodeLossy(malformed)); // �
```

UTF-8 não tem forma little-endian nem big-endian: seus valores codificados são sequências de bytes definidos individualmente. Endianness só se aplica quando uma codificação usa unidades de código com múltiplos bytes, como UTF-16.
