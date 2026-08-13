---
title: PlainDate
description: Calendar dates without a time or time zone.
---

# PlainDate

`PlainDate` represents a calendar date without a time or time zone. Its operations are immutable.

## API

- `plainDateFrom(value: string): PlainDate` parses an ISO date.
- `plainDateFromFields(fields: PlainDate): PlainDate` validates date fields.
- `plainDateToString(value: PlainDate): string` formats the date as `YYYY-MM-DD`.
- `plainDateEquals(left, right): boolean` compares dates by value.
- `plainDateAddDays`, `plainDateAddMonths`, and `plainDateAddYears` add signed calendar units.
- `plainDateAddDuration` and `plainDateSubtractDuration` apply a `Duration`.
- `plainDateWith(value, fields): PlainDate` returns a date with replacement fields.
- `plainDateUntil` and `plainDateSince` return signed `Duration` differences.
- `plainDateUntilWithOptions` and `plainDateSinceWithOptions` accept `largestUnit`, `smallestUnit`, `roundingIncrement`, and `roundingMode`.
- `plainDateDayOfWeek` and `plainDateDayOfYear` return calendar queries.

```tyrus
import { Duration, PlainDate, plainDateAddDays, plainDateFrom, plainDateSince, plainDateSubtractDuration, plainDateToString, plainDateUntil, plainDateUntilWithOptions, plainDateWith } from "tyrus:temporal";

const date: PlainDate = plainDateFrom("2026-07-09");
const text: string = plainDateToString(date); // "2026-07-09"
const next: PlainDate = plainDateAddDays(date, 1);
const holiday: PlainDate = plainDateWith(date, { year: 2026, month: 12, day: 25 });
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 1, hours: 0, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const difference: Duration = plainDateUntil(date, next);
const elapsed: Duration = plainDateSince(next, date);
const previous: PlainDate = plainDateSubtractDuration(date, duration);
const rounded: Duration = plainDateUntilWithOptions(date, next, "days", "days", 1, "trunc"); // 1 day
```
