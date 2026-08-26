```tyrus
const parts: string[] = ["tyrus", "is", "native"];
const sentence: string = parts.join(" ");
// "tyrus is native"
```

::: danger error
```tyrus
const numbers: i32[] = [1, 2, 3];
const text: string = numbers.join(", "); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:18
   |
 2 | const text: string = numbers.join(", ");
   |                      ^^^^^^^^^^^^^^^^^^ `join` is not available on `i32[]`
   |
help: use `.map(n => n.toString()).join(...)` to convert each element to string first
```
:::
