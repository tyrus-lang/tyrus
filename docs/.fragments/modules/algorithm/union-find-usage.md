```tyrus
import { UnionFind, BinaryHeap } from "tyrus:algorithm";

const uf: UnionFind = UnionFind.new(10);
uf.union(0, 1);
uf.union(2, 3);
console.log(uf.connected(0, 1));
console.log("assert:", true);
console.log(uf.connected(0, 2));
console.log("assert:", false);
uf.dispose();
```
