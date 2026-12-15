```tyrus
const counter = (count: &mut i32): (() => void) => {
    return () => {
        count += 1; // [!code error]
    };
};
```
