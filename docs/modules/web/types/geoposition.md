---
title: Type GeoPosition
description: Latitude, longitude, and accuracy from geolocation.
---

# GeoPosition

Represents the geographical position coordinates and accuracy of the client device returned by `getCurrentPosition`:

| Field | Type | Description |
|-------|------|-------------|
| `latitude` | `f64` | Latitude coordinate in decimal degrees. |
| `longitude` | `f64` | Longitude coordinate in decimal degrees. |
| `accuracy` | `f64` | Accuracy level of the coordinates measured in meters. |



<!-- @include: ../../../.fragments/modules/web/types/geoposition.md -->
