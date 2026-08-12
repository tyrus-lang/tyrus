---
title: allowSleep
description: Reverte preventSleep através do módulo nativo tyrus:os.
---

# allowSleep

`allowSleep` reverte [`preventSleep`](./prevent-sleep.md), deixando o sistema suspender normalmente de novo.

<!-- @include: ../../../.fragments/modules/os/usage-allow-sleep.md -->

## Assinatura

<SignatureBlock>allowSleep(): void throws OsError</SignatureBlock>

Idempotente: chamar isso sem nada inibido é um sucesso sem efeito, no mesmo espírito da idempotência de `preventSleep`.

### Campos de OsError

| Campo | Tipo | Significado |
|-------|------|-------------|
| `code` | `string` | Um identificador estável e legível por máquina. |
| `message` | `string` | Uma descrição legível do que deu errado. |
