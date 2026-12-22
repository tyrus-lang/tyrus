```tyrus
interface User {
    id: i32;
    name: string;
    email: string;
}

type Strict = Partial<User> & Require<User, "id">;
const bad: Strict = { name: "Ada" }; // [!code error]
```

```text
error[E2741]: property `id` is missing in object literal for type `Strict`
at /src/main.tyr:8:7
const bad: Strict = { name: "Ada" };
      ^^^
```
