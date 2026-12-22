---
title: Type WebDate
description: A moment in the time zone of the visitor.
---

# WebDate

The moment returned by [`currentDate`](../text-utilities.md), in the time zone of the visitor:

| Field | Type | Description |
|-------|------|-------------|
| `year` | `i32` | Year, such as `2026`. |
| `month` | `i32` | Month, from `1` to `12`. |
| `day` | `i32` | Day of the month, from `1`. |
| `weekday` | `i32` | Day of the week, from `1` (Monday) to `7` (Sunday). |
| `hour`, `minute`, `second` | `i32` | Time of the day, in 24 hours. |
| `isoDate` | `string` | The date as `YYYY-MM-DD`. |
| `epochMs` | `f64` | Milliseconds since 1970, as `formatDate` and `formatDateTime` take them. |

<!-- @include: ../../../.fragments/modules/web/types/webdate.md -->
