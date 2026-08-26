```tyrus
interface User {
    id: i32;
    name: string;
    email: string;
}

type UserId = PickByType<User, i32>;
const bad: UserId = { name: "Ada" }; // [!code error]
```

```text
error[E0401]: missing required field `id`
  --> src/main.tyr:7:22
   |
 7 | const bad: UserId = { name: "Ada" };
   |                      ^^^^^^^^^^^^^^ field `id` is required
   |
help: `UserId` only contains `id` (the sole `i32` field)
```
