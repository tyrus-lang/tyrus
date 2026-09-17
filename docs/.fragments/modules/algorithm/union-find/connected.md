```tyrus
const uf = UnionFind<u32>(5);

uf.union(0, 1);
uf.union(2, 3);

console.log(uf.connected(0, 1));  // true
console.log(uf.connected(0, 3));  // false
console.log(uf.connected(2, 3));  // true

```
