```tyrus
function process(value: string | i32): void {
    if (value is string) {
        print(value.length); // string length
    } else {
        print(value + 1); // i32
    }
}
```
