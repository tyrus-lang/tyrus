```tyrus
type Roles = Record<"admin" | "user", boolean>;
const perms: Roles = { admin: true, user: false };
```

```tyrus
type Roles = Record<"admin" | "user", boolean>;
const perms: Roles = { admin: true }; // [!code error]
```

```text
error[E0401]: missing required field `user`
  --> src/main.tyr:2:31
   |
 2 | const perms: Roles = { admin: true };
   |                       ^^^^^^^^^^^^^^^ field `user` is required
   |
help: add `user` to the object literal
```
