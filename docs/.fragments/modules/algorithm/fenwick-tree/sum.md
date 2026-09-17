```tyrus
const bit = FenwickTree(4);

bit.add(0, 1);
bit.add(1, 2);
bit.add(2, 3);
bit.add(3, 4);

console.log(bit.sum(0));  // 0
console.log(bit.sum(1));  // 1
console.log(bit.sum(3));  // 1 + 2 + 3
console.log(bit.sum(4));  // 1 + 2 + 3 + 4
```
