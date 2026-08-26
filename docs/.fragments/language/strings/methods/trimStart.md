```tyrus
const padded: string = "  hello  ";
const left: string = padded.trimStart(); // "hello  "
```

::: danger error
```tyrus
const value: i32 = 42;
const left: string = value.trimStart(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:33
   |
 2 | const left: string = value.trimStart();
   |                       ^^^^^^^^^^^^^^^^^ expected `string`, found `i32`
   |
help: call `.toString()` first to convert `i32` to `string`
```
:::
