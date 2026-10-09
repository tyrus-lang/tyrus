```tyrus
const main = (): void => {
    let total: i32 = 10;

    // Mutable borrow starts
    const loan: &mut i32 = &mut total;
    print(loan); // last use of `loan`

    // Non-Lexical Lifetimes (NLL) release `loan` immediately here.
    // Mutation is safe without waiting for block exit:
    total += 25;
    print(total); // 35
};
```

