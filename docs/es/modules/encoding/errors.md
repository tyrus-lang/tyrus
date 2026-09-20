---
title: EncodingError
description: Errores de los decodificadores estrictos de texto.
---

# EncodingError

<SignatureBlock>interface EncodingError { readonly code: string; readonly message: string; }</SignatureBlock>

`EncodingError` es un `Error`: un `catch (error)` sin anotación lo recibe, y `error is EncodingError` estrecha el binding a él, con todos los campos de `EncodingError`.

Los decodificadores estrictos de `tyrus:encoding` lanzan `EncodingError` cuando la entrada no está bien formada. Su `code` es estable para el manejo programático y su `message` describe el fallo. Los codecs estrictos y el análisis radix comparten los códigos estables `ERR_ENCODING_INVALID_UTF8`, `ERR_ENCODING_INVALID_UTF16`, `ERR_ENCODING_INVALID_HEX`, `ERR_ENCODING_INVALID_BASE64`, `ERR_ENCODING_INVALID_BASE32`, `ERR_ENCODING_INVALID_RADIX` y `ERR_ENCODING_INPUT_TOO_LARGE` (para desbordamiento de radix).

<!-- @include: ../../../.fragments/modules/encoding/errors/encodingerror.md -->

Use un decodificador lossy cuando sustituir por U+FFFD sea el resultado deseado, en vez de capturar un error.

Importe `EncodingError` por nombre antes de que una cláusula `catch` lo nombre. Solo los decodificadores estrictos y el análisis radix lanzan, y el compilador exige que cada llamada esté dentro de un `try` que capture `EncodingError` o en una función que declare `throws EncodingError`. Los codificadores, los decodificadores lossy y `radix.format` nunca lanzan.
