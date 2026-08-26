```tyrus
const encoded: string = "hello%20world";
const decoded: string = encoded.urlDecode(); // "hello world"

const special: string = "TitenQ%20%26%20friends";
const result: string = special.urlDecode(); // "TitenQ & friends"
```

::: danger error
```tyrus
const flag: boolean = true;
const decoded: string = flag.urlDecode(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:28
   |
 2 | const decoded: string = flag.urlDecode();
   |                        ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
