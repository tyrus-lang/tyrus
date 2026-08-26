```tyrus
const query: string = "hello world & friends";
const encoded: string = query.urlEncode(); // "hello%20world%20%26%20friends"

const path: string = "a/b?c=d";
const safe: string = path.urlEncode(); // "a%2Fb%3Fc%3Dd"
```

::: danger error
```tyrus
const flag: boolean = true;
const encoded: string = flag.urlEncode(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:28
   |
 2 | const encoded: string = flag.urlEncode();
   |                        ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
