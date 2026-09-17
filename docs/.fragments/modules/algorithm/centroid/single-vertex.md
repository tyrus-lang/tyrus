```tyrus
import { centroidDecomposition } from "tyrus:algorithm";

const single: usize[][] = [[]];
const ct = centroidDecomposition(single);

console.log(ct.parentOf(0) ?? 0);  // 0 (no parent)
console.log(ct.depth(0));  // 0
```
