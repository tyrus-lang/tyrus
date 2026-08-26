```tyrus
function process(value: string | number): void {
    if (value is string) {
        console.log(value.length); // string length
    } else {
        console.log(value + 1); // number
    }
}
```
