```tyrus
interface User {
    id: i32;
    name: string;
    email: string;
}

type PublicUser = Omit<User, "email">;
const pub: PublicUser = { id: 1, name: "Ada" };
```

```tyrus
interface User {
    id: i32;
    name: string;
    email: string;
}

type PublicUser = Omit<User, "email">;
const pub: PublicUser = { id: 1, name: "Ada" };
const email = pub.email; // [!code error]
```

```text
error[E0609]: no field `email` on object type
at /src/main.tyr:9:19
const email = pub.email;
                  ^^^^^
help: the fields are `id`, `name`
```
