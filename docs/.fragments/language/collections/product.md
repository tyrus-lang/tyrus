```tyrus
const values: i32[] = [2, 3, 4];
const product = values.product(); // inferred as i32
console.log(product); // 24

const empty: i32[] = [];
console.log(empty.product()); // 1
```
