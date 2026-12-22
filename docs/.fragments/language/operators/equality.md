```tyrus
enum Status {
    Active,
    Blocked,
}

const main = (): void => {
    let nickname: string?;
    print(nickname === "ada"); // false: there is no value
    nickname = "ada";
    print(nickname === "ada"); // true

    const code: i32 | string = 404;
    print(code === 404); // true
    print(code === "404"); // false

    const status: Status = Status.Active;
    print(status === Status.Active); // true
};
```
