```tyrus
interface User {
    id: i32;
    name: string;
    email: string;
}

type Lookup = AtLeastOne<User, "name" | "email">;
const bad: Lookup = { id: 1 }; // [!code error]
```

```text
error[E0401]: missing at least one of `name`, `email`
  --> src/main.tyr:7:24
   |
 7 | const bad: Lookup = { id: 1 };
   |                        ^^^^^^ at least one of `name` or `email` is required
   |
help: add `name` or `email` to the object literal
```
