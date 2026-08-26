```tyrus
let values: i32[] = [1, 2, 3, 4];
const removed: i32[] = values.splice(1, 2, 7, 8);
console.log(values[1]);
console.log(removed[0]);
```

::: danger error
```tyrus
const values: i32[] = [1, 2, 3, 4];
const removed: i32[] = values.splice(1, 2, 7, 8); // [!code error]
```

```text
error[E0502]: cannot mutate const array
  --> src/main.tyr:2:28
   |
 2 | const removed: i32[] = values.splice(1, 2, 7, 8);
   |                        ^^^^^^^^^^^^^^^^^^^^^^^^^^ `values` is const and deeply immutable
   |
help: declare with `let` to allow in-place mutation
```
:::
