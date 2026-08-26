```tyrus
const id: string = "42";
const padded: string = id.padStart(5, "0"); // "00042"
```

::: danger error
```tyrus
const id: string = "42";
const padded: string = id.padStart("5"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:39
   |
 2 | const padded: string = id.padStart("5");
   |                                    ^^^ expected `i64` or `usize`, found `string`
   |
help: pass a numeric target length
```
:::
