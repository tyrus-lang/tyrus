```tyrus
import { SortedMap } from "tyrus:algorithm";

const main = (): void => {
    const m = SortedMap<i32, string>();
    m.set(3, "c");
    m.set(1, "a");
    m.set(2, "b");
    m.set(2, "B");

    console.log(m.len());            // 3 (the entry for key 2 was replaced)
    console.log(m.has(2));           // true
    console.log(m.get(2) ?? "none"); // "B"
    console.log(m.min() ?? 0);       // 1
    console.log(m.max() ?? 0);       // 3

    m.delete(2);
    console.log(m.has(2));           // false
    console.log(m.isEmpty());        // false

    m.clear();
    console.log(m.isEmpty());        // true
    console.log(m.len());            // 0
};
```
