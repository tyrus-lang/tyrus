```tyrus
const original: string = "tyrus";
const borrowed: &string = &original;
console.log(borrowed); // "tyrus"

let counter: i32 = 0;
const mutable: &mut i32 = &mut counter;
```
