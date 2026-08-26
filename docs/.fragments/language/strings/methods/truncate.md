```tyrus
const text: string = "Hello, World!";
const short: string = text.truncate(5); // "Hello"
const small: string = text.truncate(3); // "Hel"
```

::: danger error
```tyrus
const text: string = "hello";
const bad: string = text.truncate("ten"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:35
   |
 2 | const bad: string = text.truncate("ten");
   |                                   ^^^^ expected `i64` or `usize`, found `string`
   |
help: pass a numeric length
```
:::
