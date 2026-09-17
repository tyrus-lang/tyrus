```tyrus
const values: i32[] = [1, 2, 3, 4];
const [evenValues, oddValues] = values.partition(value % 2 === 0);
console.log(evenValues); // [2, 4]
console.log(oddValues); // [1, 3]
console.log(values); // [1, 2, 3, 4]
```
