```tyrus
const users: string[] = ["Ada", "Grace", "Linus", "Gordon", "Margaret"];
const match: string? = users.find(name => name.startsWith("G"));
// "Grace"
```

::: danger error
```tyrus
const users: string[] = ["Ada", "Grace", "Linus", "Gordon", "Margaret"];
const match: string = users.find(name => name.startsWith("G")); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:16
   |
 2 | const match: string = users.find(name => name.startsWith("G"));
   |                       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ expected `string`, found `string?`
   |
help: use `??` to provide a default or check for `undefined` before assignment
```
:::
