```tyrus
interface User {
    id: i32;
    name: string;
    email: string;
    role: string;
}

type UserSummary = Pick<User, "id" | "name">;
const summary: UserSummary = { id: 1, name: "Ada" };
```

```tyrus
interface User {
    id: i32;
    name: string;
    email: string;
}

type Bad = Pick<User, "id" | "missing">; // [!code error]
```

```text
error[E0410]: `missing` is not a key of `User`
  --> src/main.tyr:5:32
   |
 5 | type Bad = Pick<User, "id" | "missing">;
   |                               ^^^^^^^^ `missing` is not a key of `User`
   |
help: available keys are `id`, `name`, `email`
```
