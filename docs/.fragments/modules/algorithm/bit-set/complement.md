```tyrus
const bs = BitSet(100);
bs.set(3);
bs.set(5);
bs.set(7);

console.log(bs.complement().count());  // 97
console.log(bs.complement().get(1));   // true

```
