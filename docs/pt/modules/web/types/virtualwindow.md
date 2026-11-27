---
title: Tipo VirtualWindow
description: Intervalo de itens visíveis e deslocamentos de layout da virtualização.
---

# VirtualWindow

Representa métricas de fatia de virtualização calculadas retornadas por `calculateVirtualWindow`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `startIndex` | `i32` | Índice base zero do primeiro item a ser renderizado na janela virtual. |
| `endIndex` | `i32` | Índice limite superior exclusivo de itens a renderizar na janela virtual. |
| `offsetY` | `i32` | Deslocamento vertical superior em pixels para posicionamento do espaçador. |
| `totalHeight` | `i32` | Altura total calculada em pixels combinando todos os itens. |



<!-- @include: ../../../../.fragments/modules/web/types/virtualwindow.md -->
