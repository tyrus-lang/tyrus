```tyrus
import { PlainDate, PlainMonthDay, TemporalError, plainMonthDayFrom, plainMonthDayToPlainDate, plainMonthDayToString } from "tyrus:temporal";

export const example = (): void => {
    const birthday: PlainMonthDay = match plainMonthDayFrom("02-29") { Ok(result) => result, Err(error) => { printError(error.code); return; } };
    const text: string = plainMonthDayToString(birthday); // "02-29"
    const date: PlainDate = plainMonthDayToPlainDate(birthday, 2028); // 2028-02-29
};
```
