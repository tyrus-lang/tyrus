```tyrus
import * as alg from "tyrus:algorithm";

const ct = alg.centroidDecomposition([[1], [0, 2], [1]]);
console.log(ct.parentOf(1) ?? 0);  // 0 (no parent)
console.log(ct.depth(0));  // 1
```
