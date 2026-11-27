```tyr
import { MouseEvent } from "tyrus:web";

export const handleClick = (event: MouseEvent): void => {
    print(event.clientX);
};
```
