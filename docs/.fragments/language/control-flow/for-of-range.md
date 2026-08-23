```tyrus
let sum: i32 = 0;
for (const i of 0..5) {
    sum += i;
}
console.log(sum);
// 10 -- 0..5 excludes 5
```

```tyrus
const main = (): void => {
    for (const i of 0..=3) {
        console.log(i); // 0, 1, 2, 3 -- 0..=3 includes 3
    }
};
```
