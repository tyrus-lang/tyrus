---
title: tyrus:simd
description: Operaciones vectorizadas explícitas sobre arrays numéricos.
---

# tyrus:simd

`tyrus:simd` ofrece operaciones vectorizadas explícitas sobre arrays. `simd.add` acepta arrays del mismo tamaño de `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` o `f64`, y devuelve un array nuevo dentro de `Result<T[], SimdError>`. El desbordamiento de enteros con signo sigue las comprobaciones del runtime del lenguaje; la suma sin signo hace wrap.

## Suma

Importa el namespace del módulo y la interfaz de error:

<!-- @include: ../../../.fragments/modules/simd/add.md -->

Si los tamaños son distintos, `add` devuelve `Err` con el código `ERR_SIMD_LENGTH_MISMATCH`. Si no se puede asignar el array de resultado, devuelve `ERR_SIMD_OUT_OF_MEMORY`. Estos errores recuperables no provocan panic. Otros tipos numéricos, incluidos `i128`, `u128`, `f128`, `isize`, `usize` y `decimal`, no están aceptados.

La implementación procesa grupos completos del ancho vectorial y maneja de forma segura los elementos restantes. El compilador elige los tipos de elemento y anchos disponibles; esta API no promete una aceleración fija entre objetivos.
