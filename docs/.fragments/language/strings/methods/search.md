```tyrus
const email: string = "user@example.com";
const atSign: i64 = email.search(/@/); // 4
```

::: danger error
```tyrus
const email: string = "user@example.com";
const atSign: i64 = email.search("@"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:37
   |
 2 | const atSign: i64 = email.search("@");
   |                                  ^^^ expected `RegExp`, found `string`
   |
help: use a `RegExp` literal (`/pattern/`) instead of a string
```
:::
