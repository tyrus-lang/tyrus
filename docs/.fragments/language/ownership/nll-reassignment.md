```tyrus
let a: i32 = 1;
let b: i32 = 2;
const first: &mut i32 = &mut a;
first = 10; // writes to `a`
const second: &mut i32 = &mut b; // the borrow of `a` has ended
second += 5;
print(a, b); // 10 7
```
