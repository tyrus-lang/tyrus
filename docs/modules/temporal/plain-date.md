---
title: PlainDate
description: Calendar dates without a time or time zone.
---

# PlainDate

`PlainDate` represents a calendar date without a time or time zone. Its operations are immutable.

## API

- `plainDateFrom(value: string): Result<PlainDate, TemporalError>` parses an ISO date.
- `plainDateFromFields(fields: PlainDate): PlainDate` validates date fields.
- `plainDateToString(value: PlainDate): string` formats the date as `YYYY-MM-DD`.
- `plainDateEquals(left, right): boolean` compares dates by value.
- `plainDateAddDays`, `plainDateAddMonths`, and `plainDateAddYears` add signed calendar units.
- `plainDateAddDuration` and `plainDateSubtractDuration` apply a `Duration`.
- `plainDateWith(value, fields): PlainDate` returns a date with replacement fields.
- `plainDateUntil` and `plainDateSince` return signed `Duration` differences.
- `plainDateUntilWithOptions` and `plainDateSinceWithOptions` accept `largestUnit`, `smallestUnit`, `roundingIncrement`, and `roundingMode`.
- `plainDateDayOfWeek` and `plainDateDayOfYear` return calendar queries.

<!-- @include: ../../.fragments/modules/temporal/plain-date/api.md -->
