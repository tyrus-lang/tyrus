```tyrus
interface Account {
    id: i32;
    email: string;
    active: boolean;
}

type AccountKey = keyof Account;
type AccountPatch = Partial<Account>;
type PublicAccount = Omit<Account, "active">;
type Handler = (i32) => string;
type HandlerResult = ReturnType<Handler>;
```
