```tyrus
const padded: string = "  hello  ";
const right: string = padded.trimEnd(); // "  hello"
```

::: danger error
```tyrus
const value: i32 = 42;
const right: string = value.trimEnd(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:34
   |
 2 | const right: string = value.trimEnd();
   |                        ^^^^^^^^^^^^^^^ expected `string`, found `i32`
   |
help: call `.toString()` first to convert `i32` to `string`
```
:::
