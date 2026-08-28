---
title: UTF-16
description: Conversão de unidades de código e ordem de bytes UTF-16.
---

# UTF-16

<SignatureBlock>utf16.encode(text: string): u16[]</SignatureBlock>

<SignatureBlock>utf16.encodeLE(text: string): u8[]</SignatureBlock>

<SignatureBlock>utf16.encodeBE(text: string): u8[]</SignatureBlock>

<SignatureBlock>utf16.decode(units: u16[]): string throws EncodingError</SignatureBlock>

<SignatureBlock>utf16.decodeLossy(units: u16[]): string</SignatureBlock>

<SignatureBlock>utf16.decodeLE(bytes: u8[]): string throws EncodingError</SignatureBlock>

<SignatureBlock>utf16.decodeLELossy(bytes: u8[]): string</SignatureBlock>

<SignatureBlock>utf16.decodeBE(bytes: u8[]): string throws EncodingError</SignatureBlock>

<SignatureBlock>utf16.decodeBELossy(bytes: u8[]): string</SignatureBlock>

Importe `utf16` de `tyrus:encoding`. `encode(text)` retorna unidades `u16` independentes do host. `encodeLE(text)` e `encodeBE(text)` retornam arrays de bytes na ordem escolhida explicitamente. `decode`, `decodeLE` e `decodeBE` são estritos; os métodos `Lossy` correspondentes substituem sequências surrogate inválidas por U+FFFD.

```tyrus
import { utf16 } from "tyrus:encoding";

const units: u16[] = utf16.encode("A😀");
const littleEndian: u8[] = utf16.encodeLE("A😀");
const bigEndian: u8[] = utf16.encodeBE("A😀");
const malformed: u16[] = [55296];

print(utf16.decode(units)); // A😀
print(utf16.decodeLE(littleEndian)); // A😀
print(utf16.decodeBE(bigEndian)); // A😀
print(utf16.decodeLossy(malformed)); // �
```

Decoders orientados a bytes exigem uma quantidade par de bytes. As variantes estritas lançam `EncodingError` para comprimento ímpar ou sequência surrogate inválida; as variantes lossy reparam apenas sequências surrogate inválidas.
