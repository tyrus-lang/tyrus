```tyrus
const text: string = "order-123";
const result: string[]? = text.match(/^order-(\d+)$/);
if (result) {
    const orderId: string = result[0]; // "order-123"
    const digits: string = result[1]; // "123"
}
```

::: danger error
```tyrus
const text: string = "order-123";
const result: string[]? = text.match("order"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:42
   |
 2 | const result: string[]? = text.match("order");
   |                                      ^^^^^^^ expected `RegExp`, found `string`
   |
help: use a `RegExp` literal (`/pattern/`) instead of a string
```
:::
