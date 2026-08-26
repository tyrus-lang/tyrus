```tyrus
const matrix: i32[][] = [[1, 2], [3, 4], [5]];
const flat: i32[] = matrix.flat();
// [1, 2, 3, 4, 5]
```

::: danger error
```tyrus
const matrix: i32[][] = [[1, 2], [3, 4], [5]];
const flat: string[] = matrix.flat(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:14
   |
 2 | const flat: string[] = matrix.flat();
   |              ^^^^^^ expected `i32`, found `string`
   |
help: change the annotation to `i32[]`
```
:::
