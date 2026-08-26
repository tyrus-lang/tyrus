```tyrus
const values: i32[] = [10, 20, 30, 40];
const total: i32 = values.reduce((sum, value) => sum + value, 0);
// 100
```

::: danger error
```tyrus
const values: i32[] = [10, 20, 30, 40];
const total: i64 = values.reduce((sum, value) => sum + value, 0); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:14
   |
 2 | const total: i64 = values.reduce((sum, value) => sum + value, 0);
   |              ^^^ expected `i32`, found `i64`
   |
help: the accumulator type matches the initial value type; change the annotation to `i32`
```
:::
