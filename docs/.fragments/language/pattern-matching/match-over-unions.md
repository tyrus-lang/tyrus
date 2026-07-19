```tyrus
type Result =
    | { tag: "success"; data: string }
    | { tag: "error"; code: i32; message: string };

const res: Result = { tag: "error", code: 404, message: "Not Found" };

match (res) {
    when ({ tag: "success", data }) => {
        console.log(`Data: ${data}`); // "Data: ..."
    }
    when ({ tag: "error", code, message }) if (code === 404) => {
        console.log(`Error specific 404: ${message}`); // "Error specific 404: Not Found"
    }
    when ({ tag: "error", message }) => {
        console.log(`Other error: ${message}`); // "Other error: ..."
    }
    _ => {
        console.log("Unknown result");
    }
}
```
