```tyrus
import { replace } from "tyrus:memory";

function main(): void {
    let value: i32 = 4;
    const previous: i32 = replace(value, 12);
    print(value); // 12
    print(previous); // 4
}
```
