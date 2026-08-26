```tyrus
const shout: string = "TYRUS";
const quiet: string = shout.toLowerCase(); // "tyrus"
```

::: danger error
```tyrus
const flag: boolean = true;
const lower: string = flag.toLowerCase(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:34
   |
 2 | const lower: string = flag.toLowerCase();
   |                        ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
