```tyrus
const port: i32 = 8080;

const port: i32 = 3000; // [!code error]
```

```text
error[E0428]: identifier `port` is declared more than once in this scope
at /src/main.tyr:3:7
const port: i32 = 3000;
      ^^^^
related: previous declaration of `port` is here
at /src/main.tyr:1:7
const port: i32 = 8080;
      ^^^^
```
