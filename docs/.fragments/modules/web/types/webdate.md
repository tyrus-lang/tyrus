```tyrus
import { WebDate, currentDate, formatDate } from "tyrus:web";

export const Today = () => {
    const now: WebDate = currentDate();
    return (<time dateTime={now.isoDate}>{formatDate(now.epochMs, "en-US", "long")}</time>);
};
```
