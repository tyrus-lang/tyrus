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



Os helpers de bateria, EyeDropper e captura de elementos retornam dentro de `Result` falhas de API ausente, contexto seguro, cancelamento, seletor, alvo ausente, canvas e operação. Seus códigos estáveis usam os prefixos `ERR_WEB_BATTERY_*`, `ERR_WEB_EYEDROPPER_*` e `ERR_WEB_SCREENSHOT_*`.


As APIs de tarefas de worker retornam falhas dentro de `Result` com códigos estáveis para Workers sem suporte, falha na criação, erro do worker, resultado não serializável, pool indisponível e descarte do owner: `ERR_WEB_WORKER_UNSUPPORTED`, `ERR_WEB_WORKER_CREATE_FAILED`, `ERR_WEB_WORKER_TASK_FAILED`, `ERR_WEB_WORKER_RESULT_SERIALIZE`, `ERR_WEB_WORKER_POOL_UNAVAILABLE` e `ERR_WEB_WORKER_DISPOSED`.

O cliente IndexedDB configurável retorna falhas de abertura, transação, API indisponível, configuração inválida e ação inválida dentro de `Result`, usando `ERR_WEB_INDEXEDDB_UNSUPPORTED`, `ERR_WEB_INDEXEDDB_INVALID_CONFIG`, `ERR_WEB_INDEXEDDB_INVALID_ACTION`, `ERR_WEB_INDEXEDDB_OPEN_FAILED` e `ERR_WEB_INDEXEDDB_TRANSACTION_FAILED`.

O carregamento de fontes e as operações de notificação, compartilhamento, Screen Wake Lock e WebRTC retornam erros estáveis `ERR_WEB_FONT_*`, `ERR_WEB_NOTIFICATION_*`, `ERR_WEB_SHARE_*`, `ERR_WEB_WAKE_LOCK_*` e `ERR_WEB_WEBRTC_*` dentro de `Result` para permissão negada, cancelamento, API indisponível, entrada inválida e falhas da operação.


<!-- @include: ../../../../.fragments/modules/web/types/weberror.md -->
