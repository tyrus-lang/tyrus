```tyrus
const title: string = "Como criar uma API em Tyrus!";
const slug: string = title.toSlugCase(); // "como-criar-uma-api-em-tyrus"

const greeting: string = "Hällo Wörld";
const clean: string = greeting.toSlugCase(); // "hallo-world"
```

::: danger error
```tyrus
const flag: boolean = true;
const slug: string = flag.toSlugCase(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:27
   |
 2 | const slug: string = flag.toSlugCase();
   |                       ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
