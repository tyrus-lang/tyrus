```tyrus
interface Account {
    id: i32;
    email: string;
}

type Key = keyof Account;
const k: Key = "id";
```

```tyrus
interface Account {
    id: i32;
    email: string;
}

type Key = keyof Account;
const k: Key = "missing"; // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:6:18
   |
 6 | const k: Key = "missing";
   |                ^^^^^^^^^ expected `"id" | "email"`, found `"missing"`
   |
help: use one of the valid keys: `"id"` or `"email"`
```
