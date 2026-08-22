```tyrus
async function value(): Promise<i32> {
    return 7;
}

async function main(): Promise<void> {
    const pending = value();
    const first = await pending;
    const second = await pending; // [!code error]
    console.log(first + second);
}
```
