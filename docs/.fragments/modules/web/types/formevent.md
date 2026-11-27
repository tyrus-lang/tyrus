```tyr
import { FormEvent } from "tyrus:web";

export const handleInput = (event: FormEvent): void => {
    print(event.target.value);
};
```
