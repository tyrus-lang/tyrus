---
title: mime
description: Gets MIME type from file extension.
---

# mime

Retorna o tipo MIME de um arquivo com base na extensão. Não retorna valor quando a extensão é desconhecida ou o caminho não tem extensão. Diferentemente das operações que retornam `Result`, `mime` não possui falha recuperável.

<SignatureBlock label="Assinatura">mime(path: string): string?</SignatureBlock>

## Example

<!-- @include: ../../../.fragments/modules/fs/mime/example.md -->
