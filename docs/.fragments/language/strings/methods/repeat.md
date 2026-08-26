```tyrus
const divider: string = "-".repeat(20); // "--------------------"
const pattern: string = "ab".repeat(3); // "ababab"
```

::: danger error
```tyrus
const divider: string = "-".repeat("20"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:1:29
   |
 1 | const divider: string = "-".repeat("20");
   |                                    ^^^^ expected `i64` or `usize`, found `string`
   |
help: pass a numeric count
```
:::
