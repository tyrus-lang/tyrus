---
title: PlainTime
description: Clock times without a date or time zone.
---

# PlainTime

`PlainTime` represents a clock time without a date or time zone. Addition wraps across midnight and preserves nanosecond precision.

## API

- `plainTimeFrom(value: string): Result<PlainTime, TemporalError>` parses ISO clock text.
- `plainTimeFromFields(fields: PlainTime): PlainTime` validates time fields.
- `plainTimeToString(value: PlainTime): string` formats the clock time.
- `plainTimeEquals(left, right): boolean` compares times by value.
- `plainTimeAddSeconds` and `plainTimeAddNanoseconds` add signed clock units with wrapping.
- `plainTimeAddDuration` and `plainTimeSubtractDuration` apply a fixed clock `Duration`.
- `plainTimeUntil` and `plainTimeSince` return signed `Duration` differences.
- `plainTimeUntilWithOptions` and `plainTimeSinceWithOptions` accept `largestUnit`, `smallestUnit`, `roundingIncrement`, and `roundingMode`.
- `plainTimeSecondsUntil` and `plainTimeNanosecondsUntil` return scalar differences.

<!-- @include: ../../.fragments/modules/temporal/plain-time/api.md -->
