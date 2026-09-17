```tyrus
import { SortedMap } from "tyrus:algorithm";

const main = (): void => {
    const m = SortedMap<string, i32>();
    m.set("banana", 2);
    m.set("apple", 1);
    m.set("cherry", 3);

    console.log(m.min() ?? "none");      // "apple"
    console.log(m.max() ?? "none");      // "cherry"
    console.log(m.get("apple") ?? 0);    // 1
};
```
