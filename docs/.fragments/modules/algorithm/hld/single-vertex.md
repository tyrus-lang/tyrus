```tyrus
import { heavyLightDecomposition } from "tyrus:algorithm";

const single: usize[][] = [[]];
const hld = heavyLightDecomposition(single, 0);

console.log(hld.queryPath(0, 0));  // [[0, 0]]
```
