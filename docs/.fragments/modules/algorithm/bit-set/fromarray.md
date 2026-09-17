```tyrus
const indexes: usize[] = [3, 5, 10];
const bs = BitSet.fromArray(indexes);

console.log(bs.count());  // 3
console.log(bs.get(10));  // true
console.log(bs.get(4));   // false

```
