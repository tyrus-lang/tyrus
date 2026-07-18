```tyrus
const findAccount = (id: i32): Account? => {
    if (id > 0) {
        return { id, nickname: "ada" };
    }
    return;  // absence -- no null, no undefined
};

const account: Account? = findAccount(1);
console.log(account?.nickname ?? "anon");

// Uninitialized optional starts empty
let pending: i32?;
console.log(pending ?? 0);  // 0
```
