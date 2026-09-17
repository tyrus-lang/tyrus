```tyrus
import { SortedSet } from "tyrus:algorithm";

const main = (): void => {
    const s = SortedSet<i32>();
    s.insert(3);
    s.insert(1);
    s.insert(2);
    s.insert(2);

    console.log(s.len());        // 3 (duplicates are ignored)
    console.log(s.contains(2));  // true
    console.log(s.min() ?? 0);   // 1
    console.log(s.max() ?? 0);   // 3

    s.remove(2);
    console.log(s.contains(2));  // false
    console.log(s.isEmpty());    // false

    s.clear();
    console.log(s.isEmpty());    // true
    console.log(s.len());        // 0
};
```
