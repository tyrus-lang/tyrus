---
title: Tipo GeoPosition
description: Latitud, longitud y precisión de geolocalización.
---

# GeoPosition

Representa las coordenadas de posición geográfica y precisión del dispositivo cliente devueltas por `getCurrentPosition`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `latitude` | `f64` | Coordenada de latitud en grados decimales. |
| `longitude` | `f64` | Coordenada de longitud en grados decimales. |
| `accuracy` | `f64` | Nivel de precisión de las coordenadas medido en metros. |



<!-- @include: ../../../../.fragments/modules/web/types/geoposition.md -->
