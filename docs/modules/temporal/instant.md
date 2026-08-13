---
title: Instant
description: Absolute points on the tyrus timeline.
---

# Instant

`Instant` represents an absolute point on the timeline with signed seconds and a non-negative nanosecond remainder.

## API

- `instantNow(): Instant` reads the current native clock.
- `instantFrom(value: string): Instant` parses an ISO instant.
- `instantFromEpochMilliseconds(milliseconds: i64): Instant` creates an instant from Unix epoch milliseconds.
- `instantToEpochMilliseconds(value: Instant): i64` converts an instant to epoch milliseconds.
- `instantToString(value: Instant): string` formats an instant as UTC ISO text.
- `instantAddDuration` and `instantSubtractDuration` apply fixed-length durations; calendar units are rejected.
- `instantToZonedDateTime(value: Instant, timeZone: TimeZone): ZonedDateTime` associates an instant with a checked-in IANA zone.

```tyrus
import { Duration, Instant, TimeZone, ZonedDateTime, instantAddDuration, instantFrom, instantFromEpochMilliseconds, instantNow, instantToEpochMilliseconds, instantToString, instantToZonedDateTime, timeZone } from "tyrus:temporal";

const now: Instant = instantNow();
const parsed: Instant = instantFrom("2026-07-09T15:30:00Z");
const epoch: Instant = instantFromEpochMilliseconds(0);
const milliseconds: i64 = instantToEpochMilliseconds(epoch); // 0
const text: string = instantToString(epoch); // "1970-01-01T00:00:00Z"
const second: Duration = { years: 0, months: 0, weeks: 0, days: 0, hours: 0, minutes: 0, seconds: 1, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const later: Instant = instantAddDuration(epoch, second);
const paris: TimeZone = timeZone("Europe/Paris");
const zoned: ZonedDateTime = instantToZonedDateTime(parsed, paris);
```
