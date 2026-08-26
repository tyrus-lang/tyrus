```tyrus
const path: string = "src/main.tyr";
const lastSlash: i64 = path.lastIndexOf("/"); // 3
```

::: danger error
```tyrus
const path: string = "src/main.tyr";
const lastSlash: i64 = path.lastIndexOf(42); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:45
   |
 2 | const lastSlash: i64 = path.lastIndexOf(42);
   |                                         ^^ expected `string`, found `i32`
   |
help: pass a string value
```
:::
