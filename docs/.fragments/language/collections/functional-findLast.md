```tyrus
const users: string[] = ["Ada", "Grace", "Linus", "Gordon", "Margaret"];
const last: string? = users.findLast(name => name.startsWith("G"));
// "Gordon"
```

::: danger error
```tyrus
const users: string[] = ["Ada", "Grace", "Linus", "Gordon", "Margaret"];
const last: string = users.findLast(name => name.startsWith("G")); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:15
   |
 2 | const last: string = users.findLast(name => name.startsWith("G"));
   |                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ expected `string`, found `string?`
   |
help: use `??` to provide a default or check for `undefined` before assignment
```
:::
