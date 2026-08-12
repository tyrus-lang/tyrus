---
title: cancel
description: Cancela cooperativamente uma Promise pendente através de tyrus:tasks.
---

# cancel

`cancel` altera cooperativamente uma Promise pendente para o estado cancelado.

<!-- @include: ../../../.fragments/modules/tasks/cancel.md -->

## Assinatura

<SignatureBlock>cancel&lt;T&gt;(promise: Promise&lt;T&gt;, reason: string): boolean</SignatureBlock>

Retorna `true` apenas para a chamada que realiza a transição; aguardar a Promise cancelada propaga `reason` pelo fluxo normal de erro assíncrono.
