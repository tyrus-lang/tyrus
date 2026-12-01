---
title: Tipo GeoPosition
description: Latitude, longitude e precisão da geolocalização.
---

# GeoPosition

Representa as coordenadas de posição geográfica e precisão do dispositivo cliente retornadas por `getCurrentPosition`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `latitude` | `f64` | Coordenada de latitude em graus decimais. |
| `longitude` | `f64` | Coordenada de longitude em graus decimais. |
| `accuracy` | `f64` | Nível de precisão das coordenadas medido em metros. |



<!-- @include: ../../../../.fragments/modules/web/types/geoposition.md -->
