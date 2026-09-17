```tyrus
const values: i32[] = [2, 3, 4];
const average = values.avg(); // inferred as f64?
console.log(average ?? 0.0); // 3.0

const empty: i32[] = [];
console.log(empty.avg() ?? 0.0); // 0.0
```
