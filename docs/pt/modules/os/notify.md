---
title: notify
description: Mostre uma notificação nativa do sistema através do módulo nativo tyrus:os.
---

# notify

`notify` mostra uma notificação nativa do sistema.

<SignatureBlock label="Assinatura">notify(title: string, body: string, options?: NotifyOptions): void</SignatureBlock>



<!-- @include: ../../../.fragments/modules/os/usage-notify.md -->
`options` assume os padrões da própria plataforma para cada campo quando omitido.

### Campos de NotifyOptions

| Campo | Tipo | Significado |
|-------|------|-------------|
| `icon` | `string?` | O nome ou caminho de um ícone para mostrar junto da notificação. |
| `urgency` | `NotifyUrgency?` | Veja [NotifyUrgency](#membros-de-notifyurgency). Padrão é `Normal`. |
| `timeout` | `u32?` | Por quanto tempo a notificação fica visível, em milissegundos, antes do ambiente de desktop dispensá-la automaticamente. |

### Membros de NotifyUrgency

| Membro | Significado |
|--------|-------------|
| `Low` | Prioridade baixa, o ambiente de desktop pode nem mostrar em modo "não perturbe". |
| `Normal` | Prioridade padrão. |
| `Critical` | Prioridade alta, alguns ambientes de desktop mantêm na tela até ser dispensada. |

::: tip Sem servidor gráfico, sem notificação
Numa máquina headless (um runner de CI, um container, um servidor sem sessão gráfica), isto é um no-op silencioso em vez de um erro, não há daemon de notificação pra mostrar nada.
:::
