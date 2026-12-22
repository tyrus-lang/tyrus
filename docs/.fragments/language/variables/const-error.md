```tyrus
const maxRetries: i32 = 3;

maxRetries = 5; // [!code error]
```

```text
error[E0384]: cannot assign to immutable variable `maxRetries`
at /src/main.tyr:3:1
maxRetries = 5;
^^^^^^^^^^
at /src/main.tyr:1:7
const maxRetries: i32 = 3;
      ^^^^^^^^^^ `maxRetries` is declared here with `const`
help: declare `maxRetries` with `let` to allow assignment
```
