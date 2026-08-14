```tyrus
import { BubbleSort } from "tyrus:algorithm";

const execution = BubbleSort([4, 1, 3, 2]);

execution.step();
const first: i32[] = execution.values();
console.log(execution.pass(), execution.left(), execution.right(), execution.swapped()); // 0 0 1 true
console.log(first[0], first[1], first[2], first[3]); // 1 4 3 2

const sorted: i32[] = execution.run();
console.log(sorted[0], sorted[1], sorted[2], sorted[3]); // 1 2 3 4
console.log(execution.comparisons(), execution.swaps(), execution.done()); // 6 4 true

execution.reset();
const original: i32[] = execution.values();
console.log(original[0], original[1], original[2], original[3]); // 4 1 3 2
```
