```tyr
import { Signal, signal } from "tyrus:web";

let [count] = signal<i32>(0);
const counter: Signal<i32> = count;
print(counter); // 0
```
