```tyrus
const numbers: i32[] = [1, 2, 3, 4, 5, 6];
console.log(numbers.count());               // 6
console.log(numbers.count(3));              // 1
console.log(numbers.count(value % 2 === 0)); // 3
console.log(numbers.count(value > 3));       // 3
```
