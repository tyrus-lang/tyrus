```tyrus
import { Duration, PlainDate, durationFromFields, durationRound, durationTotal, plainDateAddDuration, plainDateFrom } from "tyrus:temporal";

const duration: Duration = durationFromFields({ years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 30, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 });
const minutes: i64 = durationTotal(duration, "minutes"); // 90
const date: PlainDate = plainDateFrom("2026-07-09");
const oneDay: Duration = durationFromFields({ years: 0, months: 0, weeks: 0, days: 1, hours: 0, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 });
const result: PlainDate = plainDateAddDuration(date, oneDay); // 2026-07-10
const rounded: Duration = durationRound(duration, "minutes", 15, "halfExpand", date); // 1h 30m
```
