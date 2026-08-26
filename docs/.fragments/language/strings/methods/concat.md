```tyrus
const first: string = "Hello";
const second: string = " World";
const combined: string = first.concat(second); // "Hello World"
```

::: danger error
```tyrus
const first: string = "Hello";
const combined: string = first.concat(42); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:38
   |
 2 | const combined: string = first.concat(42);
   |                                       ^^ expected `string`, found `i32`
   |
help: call `.toString()` first or pass a string
```
:::
