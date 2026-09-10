```tyrus
async function run(command: string): Promise<i32> throws ProcessError {
    const child: ChildProcess = exec(command);
    return await child.wait();
}
```

::: danger error
```tyrus
const child: ChildProcess = exec(42); // [!code error]
```
:::
