```tyrus
function handle(value: string | number): void {
    if (value not is string) {
        console.log(value + 1); // number
    } else {
        console.log(value.length); // string
    }
}
```
