```tyrus
type PaymentStatus = { tag: "pending" } | { tag: "paid"; amount: i32 };

const describe = (status: PaymentStatus): void => {
    match (status) {
        { tag: "pending" } => {
            print("pending");
        }
        ({ tag: "paid", amount }) => {
            print(amount);
        }
    }
};
```
