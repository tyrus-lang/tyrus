```tyrus
const main = (): void => {
    let names: string[] = ["Ada", "Grace"];
    for (const name of names) {
        names.push(name.toUpperCase()); // the loop visits only "Ada" and "Grace"
    }
    print(names); // ["Ada", "Grace", "ADA", "GRACE"]
};
```
