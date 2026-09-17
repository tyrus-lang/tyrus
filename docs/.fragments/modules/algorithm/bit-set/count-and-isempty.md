```tyrus
const bs = BitSet(100);

console.log(bs.count());     // 0
console.log(bs.isEmpty());   // true

bs.set(1);
bs.set(2);

console.log(bs.count());    // 2
console.log(bs.isEmpty());  // false

```
