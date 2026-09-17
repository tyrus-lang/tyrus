```tyrus
const bs = BitSet(100);

bs.set(5);
bs.set(10, true);
bs.set(3, false);

console.log(bs.get(5));   // true
console.log(bs.get(3));   // false
console.log(bs.get(10));  // true

```
