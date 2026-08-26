```tyrus
const text: string = "Hello, World!";
const short: string = text.truncateEllipsis(8); // "Hello..."
const fits: string = "hello".truncateEllipsis(10); // "hello"
```

::: danger error
```tyrus
const text: string = "hello";
const bad: string = text.truncateEllipsis("ten"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:42
   |
 2 | const bad: string = text.truncateEllipsis("ten");
   |                                            ^^^^ expected `i64` or `usize`, found `string`
   |
help: pass a numeric length
```
:::
