---
title: EncodingError
description: Errores de los decodificadores estrictos de texto.
---

# EncodingError

<SignatureBlock>interface EncodingError { readonly code: string; readonly message: string; }</SignatureBlock>

`EncodingError` es un `Error`: un `catch (error)` sin anotación lo recibe, y `error is EncodingError` estrecha el binding a él, con todos los campos de `EncodingError`.

Los decodificadores estrictos de `tyrus:encoding` lanzan `EncodingError` cuando la entrada no está bien formada. Su `code` es estable para el manejo programático y su `message` describe el fallo.

<!-- @include: ../../../.fragments/modules/encoding/errors/encodingerror.md -->

Use un decodificador lossy cuando sustituir por U+FFFD sea el resultado deseado, en vez de capturar un error.
