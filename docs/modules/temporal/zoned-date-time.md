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

<!-- @include: ../../.fragments/modules/temporal/zoned-date-time/api.md -->
