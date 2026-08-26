```tyrus
const path: string = "src/main.ts";
const updated: string = path.replace(".ts", ".tyr"); // "src/main.tyr"
```

::: danger error
```tyrus
const path: string = "src/main.ts";
const updated: string = path.replace(".ts", 42); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:44
   |
 2 | const updated: string = path.replace(".ts", 42);
   |                                             ^^ expected `string`, found `i32`
   |
help: pass a string replacement
```
:::
