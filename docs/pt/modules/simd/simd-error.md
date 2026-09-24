---
title: SimdError
description: Erros recuperáveis retornados pelas operações SIMD explícitas.
---

# SimdError

`SimdError` descreve falhas recuperáveis retornadas por funções de `tyrus:simd`.

<SignatureBlock>interface SimdError { code: string; message: string; }</SignatureBlock>

`ERR_SIMD_LENGTH_MISMATCH` indica que os arrays de entrada têm tamanhos diferentes. `ERR_SIMD_OUT_OF_MEMORY` indica que não foi possível alocar o array de resultado.
