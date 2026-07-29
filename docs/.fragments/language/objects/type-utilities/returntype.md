```tyrus
type Fn = (i32) => string;
type Result = ReturnType<Fn>; // string
```

```tyrus
type NotFn = i32;
type Bad = ReturnType<NotFn>; // [!code error]
```

```text
error[E0412]: `ReturnType` requires a function type
  --> src/main.tyr:2:21
   |
 2 | type Bad = ReturnType<NotFn>;
   |                     ^^^^^ `i32` is not a function type
   |
help: pass a function type to `ReturnType`
```
