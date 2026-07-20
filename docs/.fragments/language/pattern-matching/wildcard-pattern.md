```tyrus
const status: i32 = 200;

match (status) {
    when (200) => {
        console.log("OK");
    }
    when (404) => {
        console.log("Not Found");
    }
    when (500) => {
        console.log("Server Error");
    }
    _ => {
        console.log(`Other status: ${status}`);
    }
}
// "OK"
```
