```tyrus
const value: i32 = 15;

match (value) {
    when (v) if (v < 0) => {
        console.log("Negative");
    }
    when (0) => {
        console.log("Zero");
    }
    when (v) if (v % 2 === 0) => {
        console.log("Positive even");
    }
    _ => {
        console.log("Positive odd");
    }
}
// "Positive odd"
```
