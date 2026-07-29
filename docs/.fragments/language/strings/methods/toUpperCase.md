```tyrus
const language: string = "tyrus";
const loud: string = language.toUpperCase(); // "TYRUS"
```

```tyrus
const value: i32 = 42;
const upper: string = value.toUpperCase(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:35
   |
 2 | const upper: string = value.toUpperCase();
   |                       ^^^^^^^^^^^^^^^^^^^ expected `string`, found `i32`
   |
help: call `.toString()` first to convert `i32` to `string`
```
