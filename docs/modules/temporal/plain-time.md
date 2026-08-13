---
title: PlainTime
description: Clock times without a date or time zone.
---

# PlainTime

`PlainTime` represents a clock time without a date or time zone. Addition wraps across midnight and preserves nanosecond precision.

## API

- `plainTimeFrom(value: string): PlainTime` parses ISO clock text.
- `plainTimeFromFields(fields: PlainTime): PlainTime` validates time fields.
- `plainTimeToString(value: PlainTime): string` formats the clock time.
- `plainTimeEquals(left, right): boolean` compares times by value.
- `plainTimeAddSeconds` and `plainTimeAddNanoseconds` add signed clock units with wrapping.
- `plainTimeAddDuration` and `plainTimeSubtractDuration` apply a fixed clock `Duration`.
- `plainTimeUntil` and `plainTimeSince` return signed `Duration` differences.
- `plainTimeUntilWithOptions` and `plainTimeSinceWithOptions` accept `largestUnit`, `smallestUnit`, `roundingIncrement`, and `roundingMode`.
- `plainTimeSecondsUntil` and `plainTimeNanosecondsUntil` return scalar differences.

```tyrus
import { Duration, PlainTime, plainTimeAddNanoseconds, plainTimeFrom, plainTimeNanosecondsUntil, plainTimeSince, plainTimeSubtractDuration, plainTimeToString, plainTimeUntil, plainTimeUntilWithOptions } from "tyrus:temporal";

const time: PlainTime = plainTimeFrom("14:30:15.500");
const text: string = plainTimeToString(time); // "14:30:15.5"
const shiftedTime: PlainTime = plainTimeAddNanoseconds(time, 750_000_000);
const nanoseconds: i64 = plainTimeNanosecondsUntil(time, shiftedTime); // 750000000
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const later: PlainTime = plainTimeSubtractDuration(shiftedTime, duration);
const difference: Duration = plainTimeUntil(time, shiftedTime);
const elapsed: Duration = plainTimeSince(shiftedTime, time);
const rounded: Duration = plainTimeUntilWithOptions(time, shiftedTime, "hours", "minutes", 15, "halfExpand"); // 0h 45m
```
