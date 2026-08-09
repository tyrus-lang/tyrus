```tyrus
const temp: u32 = 25;
console.log(0 < temp < 100); // true

const age: i32 = 25;
console.log(18 <= age < 65); // true

const getValue = (): i32 => 25;
console.log(10 < getValue() <= 50); // true - getValue() runs once, not twice
```
