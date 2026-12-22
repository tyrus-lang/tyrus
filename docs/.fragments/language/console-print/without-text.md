```tyrus
interface Action {
    label: string;
    run: () => void;
}

function show(action: Action): void {
    print(action); // [!code error]
    print(action.label);
}
```
