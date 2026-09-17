---
title: EncodingError
description: Errors from strict text decoders.
---

# EncodingError

<SignatureBlock>interface EncodingError { readonly code: string; readonly message: string; }</SignatureBlock>

`EncodingError` is an `Error`: a `catch (error)` without an annotation receives it, and `error is EncodingError` narrows the binding to it, with every field of `EncodingError`.

Strict decoders in `tyrus:encoding` throw `EncodingError` when their input is not well-formed. Its `code` is stable for programmatic handling and its `message` describes the failure.

<!-- @include: ../../.fragments/modules/encoding/errors/encodingerror.md -->

Use a lossy decoder when replacement with U+FFFD is the desired result, rather than catching an error.
