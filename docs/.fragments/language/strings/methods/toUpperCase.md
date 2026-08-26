```tyrus
const shout: string = "tyrus";
const loud: string = shout.toUpperCase(); // "TYRUS"
```

::: danger error
```tyrus
const flag: boolean = true;
const upper: string = flag.toUpperCase(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:34
   |
 2 | const upper: string = flag.toUpperCase();
   |                       ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
