```tyrus
const values: i32[] = [2, 3, 4];
const total = values.sum(); // inferred as i32
console.log(total); // 9

const empty: i32[] = [];
console.log(empty.sum()); // 0
```
