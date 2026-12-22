```tyrus
interface Account {
    id: i32;
}

const findAccount = (found: boolean): Account? => {
    if (found) {
        return { id: 1 };
    }

    return; // empty
};

let pending: string?; // starts empty
const size: usize? = pending?.length;

print(size ?? 0); // 0
```
