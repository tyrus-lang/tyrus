---
title: Tipo DomRect
description: Limites do elemento em relação à área visível.
---

# DomRect

Representa coordenadas e dimensões retangulares de um elemento retornadas por `getElementRect`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `x` | `f64` | Posição horizontal da origem do elemento em relação à viewport. |
| `y` | `f64` | Posição vertical da origem do elemento em relação à viewport. |
| `width` | `f64` | Largura total do elemento em pixels. |
| `height` | `f64` | Altura total do elemento em pixels. |
| `top` | `f64` | Borda superior em relação à viewport. |
| `right` | `f64` | Borda direita em relação à viewport. |
| `bottom` | `f64` | Borda inferior em relação à viewport. |
| `left` | `f64` | Borda esquerda em relação à viewport. |



<!-- @include: ../../../../.fragments/modules/web/types/domrect.md -->
