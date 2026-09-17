```tyrus
import { RedBlackTree } from "tyrus:algorithm";

const main = (): void => {
    const t = RedBlackTree<i32>();
    console.log(t.isEmpty());  // true

    t.insert(5);
    t.insert(3);
    t.insert(8);
    t.insert(3);  // duplicate, ignored

    console.log(t.len());        // 3
    console.log(t.contains(3));  // true
    console.log(t.contains(4));  // false
};
```
