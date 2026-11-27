```tyr
import { TouchEvent } from "tyrus:web";

export const activeTouchCount = (event: TouchEvent): i32 => event.touchesCount;
```
