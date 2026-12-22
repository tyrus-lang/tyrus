```tyrus
import { EventTarget, queryElement } from "tyrus:web";

export const readInput = (target: EventTarget): string => target.value;

export const showLastMessage = (): void => {
    let list = queryElement("#messages");
    if (list) {
        list.scrollTop = list.scrollHeight;
    }
};
```
