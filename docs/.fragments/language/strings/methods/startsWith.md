```tyrus
const filename: string = "main.tyr";
const isSource: boolean = filename.startsWith("main."); // true
```

::: danger error
```tyrus
const filename: string = "main.tyr";
const isSource: boolean = filename.startsWith(true); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:50
   |
 2 | const isSource: boolean = filename.startsWith(true);
   |                           ^^^^^^^^^^^^^^^^^^^^^^^^^ expected `string`, found `boolean`
   |
help: pass a string literal or variable
```
:::
