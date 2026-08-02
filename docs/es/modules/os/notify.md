---
title: notify
description: Muestra una notificación nativa del sistema mediante el módulo nativo tyrus:os.
---

# notify

`notify` muestra una notificación nativa del sistema.

<!-- @include: ../../../.fragments/modules/os/usage-notify.md -->

## Firma

```tyrus
notify(title: string, body: string, options?: NotifyOptions): void
```

`options` asume los valores predeterminados de la propia plataforma para cada campo cuando se omite. Consulta [Interfaces y Enums](./types.md) para los campos de `NotifyOptions` y los miembros de `NotifyUrgency`.

::: tip Sin servidor gráfico, sin notificación
En una máquina headless (un runner de CI, un contenedor, un servidor sin sesión gráfica), esto es un no-op silencioso en lugar de un error — no hay daemon de notificaciones para mostrar nada.
:::
