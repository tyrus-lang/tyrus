```tyrus
function handle(value: string | i32): void {
    if (value not is string) {
        print(value + 1); // i32
    } else {
        print(value.length); // string
    }
}
```
