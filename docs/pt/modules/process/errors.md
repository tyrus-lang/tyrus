---
title: ProcessError
description: Inspecione falhas recuperáveis de operações de processo.
---

# ProcessError

`ProcessError` é o tipo estruturado de erro para falhas recuperáveis de processo.

<SignatureBlock>interface ProcessError { readonly code: string; readonly message: string }</SignatureBlock>

## Campos

| Campo | Tipo | Finalidade |
| --- | --- | --- |
| `code` | `string` | Identificador estável `ERR_PROCESS_*`. |
| `message` | `string` | Explicação legível. |

## Uso e erros

<!-- @include: ../../../.fragments/modules/process/errors.md -->

Falhas de início incluem argumentos inválidos, pipes indisponíveis e um executável que não pode iniciar. Código de saída diferente de zero e bytes em `stderr` são resultados normais, não valores `ProcessError`.
