```tyrus
const sentence: string = "tyrus is native";
const found: boolean = sentence.includes("native"); // true
```

::: danger error
```tyrus
const sentence: string = "tyrus is native";
const found: boolean = sentence.includes(42); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:47
   |
 2 | const found: boolean = sentence.includes(42);
   |                                          ^^ expected `string`, found `i32`
   |
help: convert the argument to a string first
```
:::
