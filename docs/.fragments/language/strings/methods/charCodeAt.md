```tyrus
const letter: string = "A";
const code: u32 = letter.charCodeAt(0); // 65
```

::: danger error
```tyrus
const letter: string = "A";
const code: u32 = letter.charCodeAt("0"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:40
   |
 2 | const code: u32 = letter.charCodeAt("0");
   |                                     ^^^ expected `i64` or `usize`, found `string`
   |
help: pass a numeric index
```
:::
