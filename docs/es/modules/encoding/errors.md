---
title: EncodingError
description: Errores de los decodificadores estrictos de texto.
---

# EncodingError

<SignatureBlock>interface EncodingError { readonly code: string; readonly message: string; }</SignatureBlock>

`EncodingError` es un `Error`: un `catch (error)` sin anotación lo recibe, y `error is EncodingError` estrecha el binding a él, con todos los campos de `EncodingError`.

Los decodificadores estrictos de `tyrus:encoding` lanzan `EncodingError` cuando la entrada no está bien formada. Su `code` es estable para el manejo programático y su `message` describe el fallo.

```tyrus
import { EncodingError, utf8 } from "tyrus:encoding";

const invalid: u8[] = [255];

try {
    print(utf8.decode(invalid));
} catch (error: EncodingError) {
    print(error.code); // ERR_ENCODING_INVALID_UTF8
}
```

Use un decodificador lossy cuando sustituir por U+FFFD sea el resultado deseado, en vez de capturar un error.
