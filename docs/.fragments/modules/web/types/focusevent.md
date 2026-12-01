```tyr
import { FocusEvent } from "tyrus:web";

export const describeFocus = (event: FocusEvent): string => {
    return event.isFocused ? "focused" : "blurred";
};
```
