```tyrus
const uf = UnionFind<u32>(5);

console.log(uf.union(0, 1));  // true
console.log(uf.union(2, 3));  // true
console.log(uf.union(0, 1));  // false

```
