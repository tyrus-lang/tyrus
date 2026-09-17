```tyrus
import { suffixTreeUkkonen, SuffixTree } from "tyrus:algorithm";

const tree: SuffixTree = suffixTreeUkkonen("mississippi");
console.log(tree.getSuffixArray()[0]);   // 10
console.log(tree.getSuffixArray()[10]);  // 2
```
