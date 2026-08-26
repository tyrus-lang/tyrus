```tyrus
interface User {
    id: i32;
    name: string;
    email: string;
}

type UserData = OmitByType<User, string>;
const bad: UserData = { name: "Ada" }; // [!code error]
```

```text
error[E0401]: missing required field `id`
  --> src/main.tyr:6:24
   |
 6 | const bad: UserData = { name: "Ada" };
   |                        ^^^^^^^^^^^^^^ field `id` is required
   |
help: `UserData` only contains `id` (the sole non-`string` field)
```
