```tyrus
import { topologicalSortKahn } from "tyrus:algorithm";

const order: usize[]? = topologicalSortKahn([[1], []]);
if (order) {
    console.log(order[0]);  // 0
}
```
