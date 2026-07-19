```tyrus
async function riskyOperation(): Promise<string> {
    const error: Error = { message: "network timeout" };
    throw error;
}

async function main(): Promise<void> {
    try {
        const result: string = await riskyOperation();
        console.log(result); // "result value"
    } catch (error: Error) {
        console.error(error.message); // "network timeout"
    } finally {
        console.log("cleanup complete");
    }
}
```
