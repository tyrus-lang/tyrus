```tyrus
const emoji: string = "hello";
for (const letter of emoji.chars()) {
    console.log(letter); // "h", "e", "l", "l", "o"
}
```

::: danger error
```tyrus
const value: i32 = 42;
for (const letter of value.chars()) { // [!code error]
}
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:26
   |
 2 | for (const letter of value.chars()) {
   |                      ^^^^^^^^^^^^^ expected `string`, found `i32`
   |
help: call `.toString()` first to convert `i32` to `string`
```
:::
