```tyrus
const makeRender = (): (() => string) => {
    const label = "item" + String(1);
    const captured = label.copy();
    const render = (): string => `${captured}!`;
    print(label); // item1
    return render;
};

const render = makeRender();
print(render()); // item1!
```
