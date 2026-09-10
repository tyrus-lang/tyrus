```tyrus
async function run(): Promise<i32> throws ProcessError {
    const child: ChildProcess = exec("tool", ["--version"]);
    await child.stdin.close();
    return await child.wait();
}
```

::: danger error
```tyrus
const child: ChildProcess = exec("tool", "--version"); // [!code error]
```
:::
