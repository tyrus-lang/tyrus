```tyrus
const label: string = "Name";
const padded: string = label.padEnd(20, "."); // "Name................"
```

::: danger error
```tyrus
const label: string = "Name";
const padded: string = label.padEnd("20"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:39
   |
 2 | const padded: string = label.padEnd("20");
   |                                     ^^^^ expected `i64` or `usize`, found `string`
   |
help: pass a numeric target length
```
:::
