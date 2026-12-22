```tyrus
const main = (): void => {
    let names: string[] = ["Ada"];
    const first: &string = &names[0];
    names.push("Grace"); // [!code error]
    print(first);
};
```
