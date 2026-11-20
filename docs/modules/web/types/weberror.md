---
title: Type WebError
description: Stable error code and readable message from web runtime failures.
---

# WebError

`WebError` represents a browser runtime failure, including DOM mounting, signal dispatch, HTTP requests, clipboard operations, and permission queries made through the web APIs.

| Field | Type | Description |
|-------|------|-------------|
| `code` | `string` | Stable error identifier (such as `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Human-readable explanation of the failure. |

The JSON fetch helpers return these errors inside `Result`, not as rejected promises. Stable request codes include `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE`, and `ERR_WEB_POST_JSON`.

Clipboard helpers return errors inside `Result` with stable codes for unsupported capabilities, insecure contexts, denied permissions, cancelled operations, invalid selectors, missing elements, and operation failures.

`loadWasm` returns loading failures inside `Result` with stable codes including `ERR_WEB_WASM_INVALID_URL`, `ERR_WEB_WASM_UNSUPPORTED`, `ERR_WEB_WASM_HTTP_ERROR`, `ERR_WEB_WASM_ABORTED`, `ERR_WEB_WASM_FETCH_FAILED`, and `ERR_WEB_WASM_INSTANTIATION_FAILED`.

Digest and HMAC helpers return errors inside `Result` with stable codes `ERR_WEB_CRYPTO_UNSUPPORTED`, `ERR_WEB_CRYPTO_DIGEST_FAILED`, and `ERR_WEB_CRYPTO_HMAC_FAILED`. Compression helpers use `ERR_WEB_COMPRESSION_UNSUPPORTED`, `ERR_WEB_COMPRESSION_FORMAT_UNSUPPORTED`, `ERR_WEB_COMPRESSION_FAILED`, `ERR_WEB_DECOMPRESSION_UNSUPPORTED`, `ERR_WEB_DECOMPRESSION_FORMAT_UNSUPPORTED`, and `ERR_WEB_DECOMPRESSION_INVALID_DATA`.

`requestPointerLock` returns stable errors for unsupported APIs, invalid selectors, missing targets, and denied requests: `ERR_WEB_POINTER_LOCK_UNSUPPORTED`, `ERR_WEB_POINTER_LOCK_INVALID_SELECTOR`, `ERR_WEB_POINTER_LOCK_TARGET_NOT_FOUND`, and `ERR_WEB_POINTER_LOCK_DENIED` (other request failures use `ERR_WEB_POINTER_LOCK_REQUEST_FAILED`).

`playAudio` returns stable errors for unsupported audio, invalid URLs, autoplay denial, unsupported media formats, and playback failures: `ERR_WEB_AUDIO_UNSUPPORTED`, `ERR_WEB_AUDIO_INVALID_URL`, `ERR_WEB_AUDIO_PLAYBACK_DENIED`, `ERR_WEB_AUDIO_FORMAT_UNSUPPORTED`, and `ERR_WEB_AUDIO_PLAYBACK_FAILED`.

Image helpers return decode, canvas, validation, and pixel-read failures inside `Result`; `extractDominantColor` uses `ERR_WEB_IMAGE_INVALID_SOURCE` and `ERR_WEB_IMAGE_READ_FAILED` in addition to the image transformation codes documented on the lifecycle page.



<!-- @include: ../../../.fragments/modules/web/types/weberror.md -->
