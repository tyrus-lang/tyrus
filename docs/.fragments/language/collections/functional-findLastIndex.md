```tyrus
const duplicates: i32[] = [1, 2, 3, 4, 1];
const lastIdx: i64 = duplicates.findLastIndex(n => n === 2);
// 3
```

::: danger error
```tyrus
const duplicates: i32[] = [1, 2, 3, 4, 1];
const lastIdx: i64 = duplicates.findLastIndex(n => n); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:53
   |
 2 | const lastIdx: i64 = duplicates.findLastIndex(n => n);
   |                                                     ^ expected `boolean`, found `i32`
   |
help: the findLastIndex predicate must return a `boolean`
```
:::
