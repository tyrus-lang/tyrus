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
