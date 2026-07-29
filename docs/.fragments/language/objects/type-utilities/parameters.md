```tyrus
type Fn = (i32, string) => boolean;
type Params = Parameters<Fn>;
```

```tyrus
type NotFn = i32;
type Bad = Parameters<NotFn>; // [!code error]
```

```text
error[E0412]: `Parameters` requires a function type
  --> src/main.tyr:2:25
   |
 2 | type Bad = Parameters<NotFn>;
   |                         ^^^^^ `i32` is not a function type
   |
help: pass a function type to `Parameters`
```
