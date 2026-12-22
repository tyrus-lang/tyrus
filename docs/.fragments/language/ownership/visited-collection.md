```tyrus
const main = (): void => {
    let names: string[] = ["Ada", "Grace"];
    names.forEach(name => {
        names.push(name.toUpperCase()); // [!code error]
    });
};
```
