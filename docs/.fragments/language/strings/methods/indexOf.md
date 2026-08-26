```tyrus
const text: string = "hello world";
const position: i64 = text.indexOf("world"); // 6
const missing: i64 = text.indexOf("rust"); // -1
```

::: danger error
```tyrus
const text: string = "hello world";
const position: i64 = text.indexOf(["hello"]); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:42
   |
 2 | const position: i64 = text.indexOf(["hello"]);
   |                                    ^^^^^^^^^ expected `string`, found `string[]`
   |
help: pass a single string, not an array
```
:::
