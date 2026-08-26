```tyrus
const word: string = "tyrus";
const letter: string = word.charAt(0); // "t"
```

::: danger error
```tyrus
const word: string = "tyrus";
const letter: string = word.charAt("0"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:37
   |
 2 | const letter: string = word.charAt("0");
   |                                    ^^^ expected `i64` or `usize`, found `string`
   |
help: pass a numeric index
```
:::
