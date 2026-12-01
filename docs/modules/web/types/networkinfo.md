---
title: Type NetworkInfo
description: Effective connection type, bandwidth, latency, and data-saver state.
---

# NetworkInfo

Represents client connection telemetry returned by `getNetworkInfo`:

| Field | Type | Description |
|-------|------|-------------|
| `effectiveType` | `string` | Effective network type (e.g., `"4g"`, `"3g"`). |
| `downlink` | `f64` | Estimated download bandwidth in megabits per second. |
| `rtt` | `i32` | Estimated round-trip latency time in milliseconds. |
| `saveData` | `boolean` | True if the user enabled the data-saver reduction mode. |



<!-- @include: ../../../.fragments/modules/web/types/networkinfo.md -->
