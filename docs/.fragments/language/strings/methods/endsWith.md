```tyrus
const filename: string = "main.tyr";
const isTyrus: boolean = filename.endsWith(".tyr"); // true
```

::: danger error
```tyrus
const filename: string = "main.tyr";
const isTyrus: boolean = filename.endsWith(42); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:47
   |
 2 | const isTyrus: boolean = filename.endsWith(42);
   |                                            ^^ expected `string`, found `i32`
   |
help: pass a string literal or variable
```
:::
