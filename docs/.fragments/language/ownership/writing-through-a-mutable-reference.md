```tyrus
interface Account {
    owner: string;
    balance: i32;
}

const deposit = (amount: &mut i32, value: i32): void => {
    amount += value;
};

const transfer = (account: &mut Account, value: i32): void => {
    account.owner = `${account.owner} (updated)`;
    deposit(&mut account.balance, value);
};

const main = (): void => {
    let account: Account = { owner: "ana", balance: 10 };
    transfer(&mut account, 5);
    print(account.owner); // ana (updated)
    print(account.balance); // 15
};
```
