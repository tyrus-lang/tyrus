```tyrus
const makeSum = (a: i32): (i32) => (i32) => i32 => {
    return (b: i32): (i32) => i32 => {
        return (c: i32): i32 => a + b + c;
    };
};

print(makeSum(1)(2)(3)); // 6
```
