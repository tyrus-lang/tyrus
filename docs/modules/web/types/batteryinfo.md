---
title: Type BatteryInfo
description: Battery charge and charging-time information.
---

# BatteryInfo

Represents device battery telemetry and charging status returned by `getBattery`:

| Field | Type | Description |
|-------|------|-------------|
| `level` | `f64` | Current battery level between `0.0` (empty) and `1.0` (full). |
| `charging` | `boolean` | True if the device battery is currently charging. |
| `chargingTime` | `f64` | Estimated time remaining until full charge in seconds. |



<!-- @include: ../../../.fragments/modules/web/types/batteryinfo.md -->
