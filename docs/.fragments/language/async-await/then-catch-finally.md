```tyrus
async function main(): Promise<void> {
    Promise.resolve(42)
        .then((value: i32) => {
            console.log(value); // 42
        })
        .catch((error: Error) => {
            console.error(error.message);
        })
        .finally(() => {
            console.log("settled");
        });
}
```
