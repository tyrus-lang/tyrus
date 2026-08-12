---
title: userName
description: Leia o nome de login do usuário ativo através do módulo nativo tyrus:os.
---

# userName

`userName` devolve o nome de login do usuário ativo (ex.: `"ada"`).

<!-- @include: ../../../.fragments/modules/os/usage-user-name.md -->

## Assinatura

<SignatureBlock>userName(): string</SignatureBlock>

::: tip Nunca falha o programa
Cai para `"unknown"` se não puder ser determinado, em vez de abortar o programa.
:::

Veja também [`whoami`](./whoami.md), que devolve o nome real em vez do login.
