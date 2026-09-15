---
title: EncodingError
description: Errors from strict text decoders.
---

# EncodingError

<SignatureBlock>interface EncodingError { readonly code: string; readonly message: string; }</SignatureBlock>

`EncodingError` is an `Error`: a `catch (error)` without an annotation receives it, and `error is EncodingError` narrows the binding to it, with every field of `EncodingError`.

Strict decoders in `tyrus:encoding` throw `EncodingError` when their input is not well-formed. Its `code` is stable for programmatic handling and its `message` describes the failure.

```tyrus
import { EncodingError, utf8 } from "tyrus:encoding";

const invalid: u8[] = [255];

try {
    print(utf8.decode(invalid));
} catch (error: EncodingError) {
    print(error.code); // ERR_ENCODING_INVALID_UTF8
}
```

Use a lossy decoder when replacement with U+FFFD is the desired result, rather than catching an error.
