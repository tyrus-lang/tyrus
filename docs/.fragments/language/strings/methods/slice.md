```tyrus
const code: string = "tyrus-lang";
const lang: string = code.slice(6); // "lang"
const sub: string = code.slice(0, 5); // "tyrus"
```

::: danger error
```tyrus
const code: string = "tyrus-lang";
const result: string = code.slice("6"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:37
   |
 2 | const result: string = code.slice("6");
   |                                   ^^^ expected `i64` or `usize`, found `string`
   |
help: pass a numeric index
```
:::
