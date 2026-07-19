```tyrus
const findAccount = (found: boolean): Account? => {
    if (found) {
        return { id: 1 };
    }
    return; // absence, with no `null` value
};

let pending: i32?;          // starts empty
const size: usize? = pending?.length;
console.log(size ?? 0); // 0
```
