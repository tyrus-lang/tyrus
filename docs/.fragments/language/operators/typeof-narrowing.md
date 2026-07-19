```tyrus
function print(value: string | i32): void {
    if (typeof value === "string") {
        console.log(value.length); // string length
    } else if (typeof value === "i32") {
        console.log(value + 1); // value + 1
    }
}
```
