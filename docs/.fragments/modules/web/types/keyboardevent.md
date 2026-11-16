```tyr
import { KeyboardEvent } from "tyrus:web";

export const handleKey = (event: KeyboardEvent): void => {
    if (event.key === "Enter") {
        event.preventDefault();
    }
};
```
