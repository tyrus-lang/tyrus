```tyrus
const uf = UnionFind<u32>(5);

console.log(uf.find(0));  // 0
console.log(uf.find(3));  // 3

uf.union(0, 1);
uf.union(1, 2);

console.log(uf.find(2));  // 0

```
