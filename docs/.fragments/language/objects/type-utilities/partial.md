```tyrus
interface Account {
    id: i32;
    email: string;
    active: boolean;
}

type AccountPatch = Partial<Account>;
const patch: AccountPatch = { email: "a@b.com" };
```

```tyrus
interface Account {
    id: i32;
    email: string;
    active: boolean;
}

type AccountPatch = Partial<Account>;
const patch: AccountPatch = { email: 42 }; // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:5:34
   |
 5 | const patch: AccountPatch = { email: 42 };
   |                                      ^^ expected `string`, found `i32`
   |
help: `email` expects a `string` value
```
