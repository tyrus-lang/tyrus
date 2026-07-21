```tyrus
const value: i32 = 15;

match (value) {
    (v) if (v < 0) => {
        console.log("Negative");
    }
    0 => {
        console.log("Zero");
    }
    (v) if (v % 2 === 0) => {
        console.log("Positive even");
    }
    _ => {
        console.log("Positive odd");
    }
}
// "Positive odd"
```
