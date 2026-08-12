---
title: cancel
description: Cancela cooperativamente una Promise pendiente a través de tyrus:tasks.
---

# cancel

`cancel` cambia cooperativamente una Promise pendiente al estado cancelado.

<!-- @include: ../../../.fragments/modules/tasks/cancel.md -->

## Firma

<SignatureBlock>cancel&lt;T&gt;(promise: Promise&lt;T&gt;, reason: string): boolean</SignatureBlock>

Retorna `true` solamente para la llamada que realiza la transición; esperar la Promise cancelada propaga `reason` por el flujo normal de error async.
