---
title: allowSleep
description: Revierte preventSleep mediante el módulo nativo tyrus:os.
---

# allowSleep

`allowSleep` revierte [`preventSleep`](./prevent-sleep.md), dejando que el sistema vuelva a suspenderse normalmente.

<!-- @include: ../../../.fragments/modules/os/usage-allow-sleep.md -->

## Firma

<SignatureBlock>allowSleep(): void throws OsError</SignatureBlock>

Idempotente: llamar a esto sin nada inhibido es un éxito sin efecto, en el mismo espíritu que la idempotencia de `preventSleep`.

### Campos de OsError

| Campo | Tipo | Significado |
|-------|------|-------------|
| `code` | `string` | Un identificador estable y legible por máquina. |
| `message` | `string` | Una descripción legible de lo que salió mal. |
