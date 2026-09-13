---
title: EncodingError
description: Errors from strict text decoders.
---

# EncodingError

<SignatureBlock>interface EncodingError { readonly code: string; readonly message: string; }</SignatureBlock>

Strict decoders in `tyrus:encoding` throw `EncodingError` when their input is not well-formed. Its `code` is stable for programmatic handling and its `message` describes the failure. The strict codecs and radix parsing share the stable codes `ERR_ENCODING_INVALID_UTF8`, `ERR_ENCODING_INVALID_UTF16`, `ERR_ENCODING_INVALID_HEX`, `ERR_ENCODING_INVALID_BASE64`, `ERR_ENCODING_INVALID_BASE32`, `ERR_ENCODING_INVALID_RADIX`, and `ERR_ENCODING_INPUT_TOO_LARGE` (for radix overflow).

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

Import `EncodingError` by name before a `catch` clause names it. Only strict decoders and radix parsing throw, and the compiler requires each call to be inside a `try` that catches `EncodingError` or in a function that declares `throws EncodingError`. Encoders, lossy decoders, and `radix.format` never throw.
