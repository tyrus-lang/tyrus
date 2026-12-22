```tyrus
interface Account {
    id: i32;
    nickname: string;
}

const findAccount = (id: i32): Account? => {
    if (id > 0) {
        return { id, nickname: "ada" };
    }

    return; // absence
};

const account: Account? = findAccount(1);
print(account?.nickname ?? "anon"); // ada

// An optional declared without a value starts empty
let pending: i32?;
print(pending ?? 0); // 0
```
