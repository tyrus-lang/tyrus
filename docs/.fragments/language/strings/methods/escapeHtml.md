```tyrus
const code: string = "<script>alert('hack')</script>";
const safe: string = code.escapeHtml(); // "&lt;script&gt;alert(&#39;hack&#39;)&lt;/script&gt;"
```

::: danger error
```tyrus
const flag: boolean = true;
const safe: string = flag.escapeHtml(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:27
   |
 2 | const safe: string = flag.escapeHtml();
   |                       ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
