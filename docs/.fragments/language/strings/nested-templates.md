```tyrus
const main = (): void => {
    const names: string[] = ["Ada", "Grace"];
    const list: string = `<ul>${names.map(name => `<li>${name}</li>`).join("")}</ul>`;
    print(list); // <ul><li>Ada</li><li>Grace</li></ul>
};
```
