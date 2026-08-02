---
title: notify
description: Mostre uma notificação nativa do sistema através do módulo nativo tyrus:os.
---

# notify

`notify` mostra uma notificação nativa do sistema.

<!-- @include: ../../../.fragments/modules/os/usage-notify.md -->

## Assinatura

```tyrus
notify(title: string, body: string, options?: NotifyOptions): void
```

`options` assume os padrões da própria plataforma para cada campo quando omitido. Veja [Interfaces e Enums](./types.md) para os campos de `NotifyOptions` e os membros de `NotifyUrgency`.

::: tip Sem servidor gráfico, sem notificação
Numa máquina headless (um runner de CI, um container, um servidor sem sessão gráfica), isto é um no-op silencioso em vez de um erro — não há daemon de notificação pra mostrar nada.
:::
