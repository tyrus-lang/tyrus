```tyrus
const colors: string[] = ["red", "green", "blue"];
const last: string = colors.at(-1); // "blue"
```

::: danger error
```tyrus
const colors: string[] = ["red", "green", "blue"];
const last: string = colors.at("x"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:35
   |
 2 | const last: string = colors.at("x");
   |                                  ^^^ expected `i64`, found `string`
   |
help: pass an integer index to at
```
:::
