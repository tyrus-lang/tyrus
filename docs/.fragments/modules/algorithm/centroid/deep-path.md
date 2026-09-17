```tyrus
import { centroidDecomposition } from "tyrus:algorithm";

const path: usize[][] = [[1], [0, 2], [1, 3], [2, 4], [3, 5], [4]];
const ct = centroidDecomposition(path);

console.log(ct.parentOf(2) ?? 0);  // 0 (no parent, global centroid)
console.log(ct.depth(2));  // 0
console.log(ct.parentOf(0) ?? 0);  // 1
console.log(ct.depth(0));  // 2
```
