---
title: PlainDateTime
description: Calendar dates combined with clock times.
---

# PlainDateTime

`PlainDateTime` composes a `PlainDate` and a `PlainTime` without a time zone. Date arithmetic carries across midnight and preserves the civil calendar.

## API

- `plainDateTimeFrom(value: string): PlainDateTime` parses ISO date-time text.
- `plainDateTimeFromFields(fields: PlainDateTime): PlainDateTime` validates composed fields.
- `plainDateTimeToString(value): string` formats ISO text with `T`.
- `plainDateTimeEquals`, `plainDateTimeWith`, `plainDateTimeAddDuration`, and `plainDateTimeSubtractDuration` provide immutable value operations.
- `plainDateTimeUntil` and `plainDateTimeSince` return signed durations.
- `plainDateTimeUntilWithOptions` and `plainDateTimeSinceWithOptions` accept `largestUnit`, `smallestUnit`, `roundingIncrement`, and `roundingMode`.

```tyrus
import { Duration, PlainDateTime, plainDateTimeAddDuration, plainDateTimeFrom, plainDateTimeToString, plainDateTimeUntil, plainDateTimeUntilWithOptions } from "tyrus:temporal";

const value: PlainDateTime = plainDateTimeFrom("2026-07-09T23:30:00");
const text: string = plainDateTimeToString(value); // "2026-07-09T23:30:00"
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const next: PlainDateTime = plainDateTimeAddDuration(value, duration); // 2026-07-10T00:30:00
const difference: Duration = plainDateTimeUntil(value, next);
const rounded: Duration = plainDateTimeUntilWithOptions(value, next, "hours", "minutes", 30, "halfExpand"); // 1h 00m
```
