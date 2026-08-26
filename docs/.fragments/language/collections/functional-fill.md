```tyrus
let buffer: i32[] = [0, 0, 0, 0, 0];

buffer.fill(7);
// [7, 7, 7, 7, 7]
```

::: danger error
```tyrus
let buffer: i32[] = [0, 0, 0, 0, 0];
buffer.fill("x"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:3:13
   |
 3 | buffer.fill("x");
   |             ^^^ expected `i32`, found `string`
   |
help: pass an `i32` value to fill
```
:::
