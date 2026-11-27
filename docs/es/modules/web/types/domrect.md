---
title: Tipo DomRect
description: Límites del elemento en relación con el área visible.
---

# DomRect

Representa coordenadas y dimensiones rectangulares de un elemento devueltas por `getElementRect`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `x` | `f64` | Posición horizontal del origen del elemento respecto a la ventana gráfica. |
| `y` | `f64` | Posición vertical del origen del elemento respecto a la ventana gráfica. |
| `width` | `f64` | Ancho total del elemento en píxeles. |
| `height` | `f64` | Alto total del elemento en píxeles. |
| `top` | `f64` | Borde superior respecto a la ventana gráfica. |
| `right` | `f64` | Borde derecho respecto a la ventana gráfica. |
| `bottom` | `f64` | Borde inferior respecto a la ventana gráfica. |
| `left` | `f64` | Borde izquierdo respecto a la ventana gráfica. |



<!-- @include: ../../../../.fragments/modules/web/types/domrect.md -->
