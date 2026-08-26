```tyrus
const version: string = "v0.1.0";
const numeric: string = version.substring(1); // "0.1.0"
```

::: danger error
```tyrus
const version: string = "v0.1.0";
const numeric: string = version.substring("1"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:41
   |
 2 | const numeric: string = version.substring("1");
   |                                           ^^^ expected `i64` or `usize`, found `string`
   |
help: pass a numeric index
```
:::
