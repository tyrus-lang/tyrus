```tyrus
const padded: string = "  hello  ";
const clean: string = padded.trim(); // "hello"
```

::: danger error
```tyrus
const value: i32 = 42;
const clean: string = value.trim(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:34
   |
 2 | const clean: string = value.trim();
   |                        ^^^^^^^^^^^^ expected `string`, found `i32`
   |
help: call `.toString()` first to convert `i32` to `string`
```
:::
