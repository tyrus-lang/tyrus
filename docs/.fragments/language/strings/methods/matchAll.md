```tyrus
const text: string = "a1 b2 c3";
const matches: string[][]? = text.matchAll(/[a-z]\d/g);
if (matches) {
    for (const match of matches) {
        console.log(match[0]); // "a1", "b2", "c3"
    }
}
```

::: danger error
```tyrus
const text: string = "a1 b2 c3";
const matches: string[][]? = text.matchAll("[a-z]"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:45
   |
 2 | const matches: string[][]? = text.matchAll("[a-z]");
   |                                            ^^^^^^^ expected `RegExp`, found `string`
   |
help: use a `RegExp` literal (`/pattern/`) instead of a string
```
:::
