```tyrus
const main = (): void => {
    const label = "item" + String(1);
    const captured = label.copy();
    const render = (): string => `${captured}!`;
    print(render()); // item1!
    print(label); // item1
};
```
