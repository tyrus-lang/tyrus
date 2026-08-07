---
title: ZonedDateTime
description: Absolute instants associated with IANA time zones.
---

# ZonedDateTime

`ZonedDateTime` combines an absolute instant with a checked-in IANA time zone. Parsing requires the bracketed IANA identifier and preserves it when formatting.

## API

- `zonedDateTimeFrom(value: string): ZonedDateTime` parses an ISO zoned date-time.
- `zonedDateTimeToInstant(value): Instant` removes the calendar projection.
- `zonedDateTimeToString(value): string` formats the value with its zone.
- `zonedDateTimeEquals(left, right): boolean` compares the complete zoned values.
- `zonedDateTimeAddDuration(value, duration): ZonedDateTime` applies a duration.
- `zonedDateTimeUntil(start, end): Duration` returns a signed difference.
- `zonedDateTimeFormat(value, pattern): string` supports `yyyy`, `MM`, `dd`, `HH`, `mm`, and `ss`.

```tyrus
import { Duration, Instant, ZonedDateTime, zonedDateTimeAddDuration, zonedDateTimeEquals, zonedDateTimeFormat, zonedDateTimeFrom, zonedDateTimeToInstant, zonedDateTimeToString, zonedDateTimeUntil } from "tyrus:temporal";

const meeting: ZonedDateTime = zonedDateTimeFrom("2026-07-09T14:30:00-03:00[America/Sao_Paulo]");
const instant: Instant = zonedDateTimeToInstant(meeting);
const text: string = zonedDateTimeToString(meeting); // "2026-07-09T14:30:00-03:00[America/Sao_Paulo]"
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const later: ZonedDateTime = zonedDateTimeAddDuration(meeting, duration);
const same: boolean = zonedDateTimeEquals(meeting, meeting); // true
const difference: Duration = zonedDateTimeUntil(meeting, later);
const formatted: string = zonedDateTimeFormat(later, "yyyy-MM-dd HH:mm"); // "2026-07-09 15:30"
```
