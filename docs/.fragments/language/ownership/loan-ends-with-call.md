```tyrus
const longest = (names: &string[]): string => {
    return names.reduce((best, name) => name.length > best.length ? name : best, "");
};

const main = (): void => {
    let names: string[] = ["Ada", "Grace"];
    const found: string = longest(&names);
    names.push("Margaret"); // OK: the call has returned
    print(found, names.length); // Grace 3
};
```
