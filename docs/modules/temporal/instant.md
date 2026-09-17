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

<!-- @include: ../../.fragments/modules/temporal/instant/api.md -->
