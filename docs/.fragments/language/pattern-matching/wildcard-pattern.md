```tyrus
const status: i32 = 200;

match (status) {
    (200) => {
        console.log("OK");
    }
    404 => {
        console.log("Not Found");
    }
    (500) => {
        console.log("Server Error");
    }
    _ => {
        console.log(`Other status: ${status}`);
    }
}
// "OK"
```
