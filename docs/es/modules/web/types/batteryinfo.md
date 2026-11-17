---
title: Tipo BatteryInfo
description: Carga de batería e información sobre el tiempo de carga.
---

# BatteryInfo

Representa la telemetría de batería del dispositivo y el estado de carga devueltos por `getBattery`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `level` | `f64` | Nivel actual de batería entre `0.0` (vacía) y `1.0` (llena). |
| `charging` | `boolean` | True si la batería del dispositivo está cargándose actualmente. |
| `chargingTime` | `f64` | Tiempo estimado restante hasta la carga completa en segundos. |



<!-- @include: ../../../../.fragments/modules/web/types/batteryinfo.md -->
