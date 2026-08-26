```tyrus
const scores: i32[] = [85, 42, 91, 38, 76, 55];
const passing: i32[] = scores.filter(score => score >= 60);
// [85, 91, 76]
```

::: danger error
```tyrus
const scores: i32[] = [85, 42, 91, 38, 76, 55];
const result: i32[] = scores.filter(score => score * 2); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:44
   |
 2 | const result: i32[] = scores.filter(score => score * 2);
   |                                                ^^^^^^^^ expected `boolean`, found `i32`
   |
help: the filter predicate must return a `boolean`
```
:::
