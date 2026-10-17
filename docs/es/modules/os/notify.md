---
title: notify
description: Muestra una notificación nativa del sistema mediante el módulo nativo tyrus:os.
---

# notify

`notify` muestra una notificación nativa del sistema.

<SignatureBlock label="Firma">notify(title: string, body: string, options?: NotifyOptions): void</SignatureBlock>



<!-- @include: ../../../.fragments/modules/os/usage-notify.md -->
`options` asume los valores predeterminados de la propia plataforma para cada campo cuando se omite.

### Campos de NotifyOptions

| Campo | Tipo | Significado |
|-------|------|-------------|
| `icon` | `string?` | El nombre o ruta de un ícono para mostrar junto a la notificación. |
| `urgency` | `NotifyUrgency?` | Consulta [NotifyUrgency](#miembros-de-notifyurgency). El valor predeterminado es `Normal`. |
| `timeout` | `u32?` | Cuánto tiempo permanece visible la notificación, en milisegundos, antes de que el entorno de escritorio la descarte automáticamente. |

### Miembros de NotifyUrgency

| Miembro | Significado |
|---------|-------------|
| `Low` | Prioridad baja, el entorno de escritorio puede no mostrarla en modo "no molestar". |
| `Normal` | Prioridad predeterminada. |
| `Critical` | Prioridad alta, algunos entornos de escritorio la mantienen en pantalla hasta que se descarta. |

::: tip Sin servidor gráfico, sin notificación
En una máquina headless (un runner de CI, un contenedor, un servidor sin sesión gráfica), esto es un no-op silencioso en lugar de un error, no hay daemon de notificaciones para mostrar nada.
:::
