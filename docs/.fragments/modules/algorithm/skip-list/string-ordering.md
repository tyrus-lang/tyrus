```tyrus
import { SkipList } from "tyrus:algorithm";

const main = (): void => {
    const words = SkipList<string>();
    words.insert("banana");
    words.insert("apple");
    words.insert("cherry");

    console.log(words.min() ?? "none");  // "apple"
    console.log(words.max() ?? "none");  // "cherry"
};
```
