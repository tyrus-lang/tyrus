---
title: Encoding
description: Conversão explícita de UTF-8 e UTF-16.
---

# Encoding

`tyrus:encoding` mantém `string` em UTF-8 e expõe conversão explícita nos limites de dados. Importe `utf8` para bytes UTF-8 e `utf16` para unidades UTF-16 ou sequências de bytes little-endian e big-endian. Os decoders estritos lançam `EncodingError`; `decodeLossy`, `decodeLELossy` e `decodeBELossy` substituem entrada inválida por U+FFFD.

## API

- [UTF-8](./utf8): `encode`, `decode` estrito e `decodeLossy` de recuperação.
- [UTF-16](./utf16): unidades de código, ordem de bytes LE/BE explícita, decoders estritos e decoders lossy.
- [EncodingError](./errors): o erro lançado pelos decoders estritos.
