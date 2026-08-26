```tyrus
const front: i32[] = [1, 2];
const back: i32[] = [3, 4];
const merged: i32[] = front.concat(back);
// [1, 2, 3, 4]
```

::: danger error
```tyrus
const front: string[] = ["a", "b"];
const merged: string[] = front.concat(42); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:35
   |
 2 | const merged: string[] = front.concat(42);
   |                          ^^^^^^^^^^^^^^^^ expected `string`, found `i32`
   |
help: pass a `string` or `string[]` to concat
```
:::
