```tyrus
import { rabinKarp } from "tyrus:algorithm";

const matches: usize[] = rabinKarp("ababa", "ba");
console.log(matches[0], matches[1]); // 1 3
```
