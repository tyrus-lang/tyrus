```tyrus
type Result = { tag: "success"; data: string } | { tag: "error"; code: i32 };

const handle = (result: Result): void => {
    match (result) {
        when ({ tag: "success", data }) => {
            console.log(data); // "data value"
        }
        when ({ tag: "error", code }) => {
            console.log(code); // error code
        }
    }
};
```
