```tyrus
type Roles = Record<"admin" | "user", boolean>;
const perms: Roles = { admin: true, user: false };
```

::: danger error
```tyrus
type Roles = Record<"admin" | "user", boolean>;
const perms: Roles = { admin: true }; // [!code error]
```

```text
error[E2741]: property `user` is missing in object literal for type `object`
at /src/main.tyr:2:7
const perms: Roles = { admin: true };
      ^^^^^
```
:::
