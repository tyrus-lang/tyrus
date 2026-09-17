```tyrus
type PaymentStatus = { tag: "pending" } | { tag: "paid"; amount: i32 };

const describe = (status: PaymentStatus): void => {
    match (status) {
        { tag: "pending" } => {
            console.log("pending");
        }
        ({ tag: "paid", amount }) => {
            console.log(amount);
        }
    }
};
```
