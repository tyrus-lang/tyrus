```tyrus
import { BinaryHeap } from "tyrus:algorithm";

const heap: BinaryHeap = BinaryHeap.new<i32>({ capacity: 8 });
heap.push(5);
heap.push(1);
heap.push(3);
console.log(heap.peek());
console.log("assert:", 1);
console.log(heap.pop());
console.log("assert:", 1);
heap.dispose();
```
