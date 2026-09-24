---
title: SimdError
description: Errores recuperables devueltos por las operaciones SIMD explícitas.
---

# SimdError

`SimdError` describe errores recuperables devueltos por las funciones de `tyrus:simd`.

<SignatureBlock>interface SimdError { code: string; message: string; }</SignatureBlock>

`ERR_SIMD_LENGTH_MISMATCH` indica que los arrays de entrada tienen tamaños distintos. `ERR_SIMD_OUT_OF_MEMORY` indica que no se pudo asignar el array de resultado.
