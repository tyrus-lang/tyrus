---
title: SimdError
description: Recoverable errors returned by explicit SIMD operations.
---

# SimdError

`SimdError` describes recoverable failures returned by functions in `tyrus:simd`.

<SignatureBlock>interface SimdError { code: string; message: string; }</SignatureBlock>

`ERR_SIMD_LENGTH_MISMATCH` indicates that the input arrays have different lengths. `ERR_SIMD_OUT_OF_MEMORY` indicates that the result array could not be allocated.
