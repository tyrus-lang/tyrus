---
title: EncodingError
description: Erros dos decoders estritos de texto.
---

# EncodingError

<SignatureBlock>interface EncodingError { readonly code: string; readonly message: string; }</SignatureBlock>

Os decoders estritos de `tyrus:encoding` lançam `EncodingError` quando a entrada não está bem-formada. Seu `code` é estável para tratamento programático e sua `message` descreve a falha. Os codecs estritos e a análise radix compartilham os códigos estáveis `ERR_ENCODING_INVALID_UTF8`, `ERR_ENCODING_INVALID_UTF16`, `ERR_ENCODING_INVALID_HEX`, `ERR_ENCODING_INVALID_BASE64`, `ERR_ENCODING_INVALID_BASE32`, `ERR_ENCODING_INVALID_RADIX` e `ERR_ENCODING_INPUT_TOO_LARGE` (para estouro de radix).

```tyrus
import { EncodingError, utf8 } from "tyrus:encoding";

const invalid: u8[] = [255];

try {
    print(utf8.decode(invalid));
} catch (error: EncodingError) {
    print(error.code); // ERR_ENCODING_INVALID_UTF8
}
```

Use um decoder lossy quando substituir por U+FFFD for o resultado desejado, em vez de capturar um erro.

Importe `EncodingError` pelo nome antes de uma cláusula `catch` citá-lo. Somente os decoders estritos e a análise radix lançam, e o compilador exige que cada chamada fique dentro de um `try` que capture `EncodingError` ou em uma função que declare `throws EncodingError`. Encoders, decoders lossy e `radix.format` nunca lançam.
