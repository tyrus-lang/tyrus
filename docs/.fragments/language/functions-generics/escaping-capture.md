```tyrus
function make(): () => i32 {
    let counter: i32 = 0;
    return (): i32 => {
        counter = counter + 1; // [!code error]
        return counter;
    };
}
```
