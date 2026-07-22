```tyrus
type Result =
    | { tag: "success"; data: string }
    | { tag: "error"; code: i32; message: string };

const handle = (res: Result): void => {
    match (res) {
        ({ tag: "success", data }) => {
            console.log(`Data: ${data}`);
        }
        ({ tag: "error", code, message }) if (code === 404) => {
            console.log(`Not found: ${message}`);
        }
        ({ tag: "error", message }) => {
            console.log(`Error: ${message}`);
        }
    }
};
```
