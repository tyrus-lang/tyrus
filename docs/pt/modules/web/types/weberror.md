---
title: Tipo WebError
description: Código estável e mensagem legível de falhas do runtime web.
---

# WebError

`WebError` representa uma falha do runtime do navegador, incluindo montagem no DOM, despacho de sinais, requisições HTTP, operações de clipboard e consultas de permissão feitas pelas APIs web.

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `code` | `string` | Identificador estável do erro (ex: `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Descrição legível da falha. |

Os helpers de requisição retornam esses erros dentro de `Result`, não como rejeições de Promise. Os códigos estáveis incluem `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE` e `ERR_WEB_POST_JSON`.

Os helpers de clipboard retornam erros dentro de `Result` com códigos estáveis para capacidades não suportadas, contextos inseguros, permissões negadas, operações canceladas, seletores inválidos, elementos ausentes e falhas da operação.

`loadWasm` retorna falhas de carregamento dentro de `Result` com códigos estáveis, incluindo `ERR_WEB_WASM_INVALID_URL`, `ERR_WEB_WASM_UNSUPPORTED`, `ERR_WEB_WASM_HTTP_ERROR`, `ERR_WEB_WASM_ABORTED`, `ERR_WEB_WASM_FETCH_FAILED` e `ERR_WEB_WASM_INSTANTIATION_FAILED`.

Os helpers de digest e HMAC retornam erros dentro de `Result` com os códigos estáveis `ERR_WEB_CRYPTO_UNSUPPORTED`, `ERR_WEB_CRYPTO_DIGEST_FAILED` e `ERR_WEB_CRYPTO_HMAC_FAILED`. Os helpers de compressão usam `ERR_WEB_COMPRESSION_UNSUPPORTED`, `ERR_WEB_COMPRESSION_FORMAT_UNSUPPORTED`, `ERR_WEB_COMPRESSION_FAILED`, `ERR_WEB_DECOMPRESSION_UNSUPPORTED`, `ERR_WEB_DECOMPRESSION_FORMAT_UNSUPPORTED` e `ERR_WEB_DECOMPRESSION_INVALID_DATA`.

`requestPointerLock` retorna erros estáveis para APIs sem suporte, seletores inválidos, alvos ausentes e solicitações negadas: `ERR_WEB_POINTER_LOCK_UNSUPPORTED`, `ERR_WEB_POINTER_LOCK_INVALID_SELECTOR`, `ERR_WEB_POINTER_LOCK_TARGET_NOT_FOUND` e `ERR_WEB_POINTER_LOCK_DENIED` (outras falhas usam `ERR_WEB_POINTER_LOCK_REQUEST_FAILED`).

`playAudio` retorna erros estáveis para áudio sem suporte, URLs inválidas, autoplay negado, formatos de mídia sem suporte e falhas de reprodução: `ERR_WEB_AUDIO_UNSUPPORTED`, `ERR_WEB_AUDIO_INVALID_URL`, `ERR_WEB_AUDIO_PLAYBACK_DENIED`, `ERR_WEB_AUDIO_FORMAT_UNSUPPORTED` e `ERR_WEB_AUDIO_PLAYBACK_FAILED`.

Os helpers de imagem retornam falhas de decodificação, canvas, validação e leitura de pixels dentro de `Result`; `extractDominantColor` usa `ERR_WEB_IMAGE_INVALID_SOURCE` e `ERR_WEB_IMAGE_READ_FAILED`, além dos códigos de transformação documentados na página de ciclo de vida.



<!-- @include: ../../../../.fragments/modules/web/types/weberror.md -->
