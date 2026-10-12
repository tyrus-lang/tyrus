---
title: PlainDateTime
description: Calendar dates combined with clock times.
---

# PlainDateTime

`PlainDateTime` composes a `PlainDate` and a `PlainTime` without a time zone. Date arithmetic carries across midnight and preserves the civil calendar.

## API

- `plainDateTimeFrom(value: string): Result<PlainDateTime, TemporalError>` parses ISO date-time text.
- `plainDateTimeFromFields(fields: PlainDateTime): PlainDateTime` validates composed fields.
- `plainDateTimeToString(value): string` formats ISO text with `T`.
- `plainDateTimeEquals`, `plainDateTimeWith`, `plainDateTimeAddDuration`, and `plainDateTimeSubtractDuration` provide immutable value operations.
- `plainDateTimeUntil` and `plainDateTimeSince` return signed durations.
- `plainDateTimeUntilWithOptions` and `plainDateTimeSinceWithOptions` accept `largestUnit`, `smallestUnit`, `roundingIncrement`, and `roundingMode`.

<!-- @include: ../../.fragments/modules/temporal/plain-date-time/api.md -->
