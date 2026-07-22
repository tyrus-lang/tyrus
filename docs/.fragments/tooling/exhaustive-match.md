```tyrus
type Result = { tag: "success"; data: string } | { tag: "error"; code: i32 };

const handle = (result: Result): void => {
    match (result) {
        ({ tag: "success", data }) => {
            console.log(data); // "data value"
        }
        ({ tag: "error", code }) => {
            console.log(code); // error code
        }
    }
};
```
