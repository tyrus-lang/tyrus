```tyrus
let stack: i32[] = [1, 2, 3];
stack.reverse();
// [3, 2, 1]
```

::: danger error
```tyrus
const stack: i32[] = [1, 2, 3];
stack.reverse(); // [!code error]
```

```text
error[E0502]: cannot mutate const array
  --> src/main.tyr:2:8
   |
 2 | stack.reverse();
   |        ^^^^^^^ `stack` is const and deeply immutable
   |
help: declare with `let` to allow in-place mutation
```
:::
