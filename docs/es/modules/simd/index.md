---
title: tyrus:simd
description: Operaciones vectorizadas explícitas sobre arrays numéricos.
---

# tyrus:simd

`tyrus:simd` ofrece operaciones vectorizadas explícitas sobre arrays. La primera operación es `simd.add`, que acepta arrays `f32[]` o `f64[]` del mismo tamaño y devuelve un array nuevo dentro de `Result<T[], SimdError>`.

## Suma

Importa el namespace del módulo y la interfaz de error:

<!-- @include: ../../../.fragments/modules/simd/add.md -->

Si los tamaños son distintos, `add` devuelve `Err` con el código `ERR_SIMD_LENGTH_MISMATCH`. Si no se puede asignar el array de resultado, devuelve `ERR_SIMD_OUT_OF_MEMORY`. Estos errores recuperables no provocan panic.

La implementación procesa grupos completos del ancho vectorial y maneja de forma segura los elementos restantes. El compilador elige los tipos de elemento y anchos disponibles; esta API no promete una aceleración fija entre objetivos.
