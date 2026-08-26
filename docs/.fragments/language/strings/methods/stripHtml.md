```tyrus
const html: string = "<p>Hello <b>World</b></p>";
const text: string = html.stripHtml(); // "Hello World"

const link: string = "<a href=\"url\">click here</a>";
const plain: string = link.stripHtml(); // "click here"
```

::: danger error
```tyrus
const flag: boolean = true;
const text: string = flag.stripHtml(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:27
   |
 2 | const text: string = flag.stripHtml();
   |                       ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
