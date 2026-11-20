---
title: Tipo WebError
description: Código estable y mensaje legible de fallos del runtime web.
---

# WebError

`WebError` representa un fallo del runtime del navegador, incluido el montaje en el DOM, el despacho de señales, las solicitudes HTTP, las operaciones del portapapeles y las consultas de permisos de las API web.

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `code` | `string` | Identificador estable del error (ej: `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Explicación legible del fallo. |

Los helpers de solicitudes devuelven estos errores dentro de `Result`, no como rechazos de Promise. Los códigos estables incluyen `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE` y `ERR_WEB_POST_JSON`.

Los helpers del portapapeles devuelven errores dentro de `Result` con códigos estables para capacidades no compatibles, contextos inseguros, permisos denegados, operaciones canceladas, selectores no válidos, elementos ausentes y fallos de operación.

`loadWasm` devuelve fallos de carga dentro de `Result` con códigos estables, incluidos `ERR_WEB_WASM_INVALID_URL`, `ERR_WEB_WASM_UNSUPPORTED`, `ERR_WEB_WASM_HTTP_ERROR`, `ERR_WEB_WASM_ABORTED`, `ERR_WEB_WASM_FETCH_FAILED` y `ERR_WEB_WASM_INSTANTIATION_FAILED`.

Los helpers de resumen y HMAC devuelven errores dentro de `Result` con los códigos estables `ERR_WEB_CRYPTO_UNSUPPORTED`, `ERR_WEB_CRYPTO_DIGEST_FAILED` y `ERR_WEB_CRYPTO_HMAC_FAILED`. Los helpers de compresión usan `ERR_WEB_COMPRESSION_UNSUPPORTED`, `ERR_WEB_COMPRESSION_FORMAT_UNSUPPORTED`, `ERR_WEB_COMPRESSION_FAILED`, `ERR_WEB_DECOMPRESSION_UNSUPPORTED`, `ERR_WEB_DECOMPRESSION_FORMAT_UNSUPPORTED` y `ERR_WEB_DECOMPRESSION_INVALID_DATA`.

`requestPointerLock` devuelve errores estables para API no compatibles, selectores no válidos, destinos ausentes y solicitudes denegadas: `ERR_WEB_POINTER_LOCK_UNSUPPORTED`, `ERR_WEB_POINTER_LOCK_INVALID_SELECTOR`, `ERR_WEB_POINTER_LOCK_TARGET_NOT_FOUND` y `ERR_WEB_POINTER_LOCK_DENIED` (otros fallos usan `ERR_WEB_POINTER_LOCK_REQUEST_FAILED`).

`playAudio` devuelve errores estables para audio no compatible, URL no válidas, autoplay denegado, formatos multimedia no compatibles y fallos de reproducción: `ERR_WEB_AUDIO_UNSUPPORTED`, `ERR_WEB_AUDIO_INVALID_URL`, `ERR_WEB_AUDIO_PLAYBACK_DENIED`, `ERR_WEB_AUDIO_FORMAT_UNSUPPORTED` y `ERR_WEB_AUDIO_PLAYBACK_FAILED`.

Los helpers de imagen devuelven fallos de decodificación, canvas, validación y lectura de píxeles dentro de `Result`; `extractDominantColor` usa `ERR_WEB_IMAGE_INVALID_SOURCE` y `ERR_WEB_IMAGE_READ_FAILED`, además de los códigos de transformación documentados en la página del ciclo de vida.



<!-- @include: ../../../../.fragments/modules/web/types/weberror.md -->
