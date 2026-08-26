```tyrus
const fruits: string[] = ["apple", "banana", "cherry"];
const hasBanana: boolean = fruits.includes("banana");
// true
```

::: danger error
```tyrus
const fruits: string[] = ["apple", "banana", "cherry"];
const hasBanana: boolean = fruits.includes(42); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:42
   |
 2 | const hasBanana: boolean = fruits.includes(42);
   |                                            ^^ expected `string`, found `i32`
   |
help: pass a `string` value to includes
```
:::
