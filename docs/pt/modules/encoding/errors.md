---
title: EncodingError
description: Erros dos decoders estritos de texto.
---

# EncodingError

<SignatureBlock>interface EncodingError { readonly code: string; readonly message: string; }</SignatureBlock>

`EncodingError` é um `Error`: um `catch (error)` sem anotação o recebe, e `error is EncodingError` estreita o binding para ele, com todos os campos de `EncodingError`.

Os decoders estritos de `tyrus:encoding` lançam `EncodingError` quando a entrada não está bem-formada. Seu `code` é estável para tratamento programático e sua `message` descreve a falha.

<!-- @include: ../../../.fragments/modules/encoding/errors/encodingerror.md -->

Use um decoder lossy quando substituir por U+FFFD for o resultado desejado, em vez de capturar um erro.
