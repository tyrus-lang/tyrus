```tyrus
const colors: string[] = ["red", "green", "blue"];
colors.forEach(color => console.log(color));
// red
// green
// blue
```

::: danger error
```tyrus
const colors: string[] = ["red", "green", "blue"];
colors.forEach((color: i32) => console.log(color)); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:21
   |
 2 | colors.forEach((color: i32) => console.log(color));
   |                 ^^^^^ expected `string`, found `i32`
   |                      |
   |                      parameter of forEach callback
   |
help: match the callback parameter type to the array element type
```
:::
