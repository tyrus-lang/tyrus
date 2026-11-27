---
title: Tipo VirtualWindow
description: Rango de elementos visibles y desplazamientos de diseño de la virtualización.
---

# VirtualWindow

Representa métricas de porción de virtualización calculadas devueltas por `calculateVirtualWindow`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `startIndex` | `i32` | Índice base cero del primer elemento a renderizar en la ventana virtual. |
| `endIndex` | `i32` | Índice límite superior exclusivo de elementos a renderizar en la ventana virtual. |
| `offsetY` | `i32` | Desplazamiento vertical superior en píxeles para posicionar espaciador. |
| `totalHeight` | `i32` | Altura total calculada en píxeles combinando todos los elementos. |



<!-- @include: ../../../../.fragments/modules/web/types/virtualwindow.md -->
