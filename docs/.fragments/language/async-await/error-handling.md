```tyrus
async function riskyOperation(): Promise<string> {
    const error: Error = { message: "network timeout", code: "ERR_NETWORK_TIMEOUT" };
    throw error;
}

async function completeAfterCleanup(): Promise<i32> {
    try {
        return 42;
    } catch (error: Error) {
        return 0;
    } finally {
        await Promise.resolve();
        console.log("cleanup before return");
    }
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
    console.log(await completeAfterCleanup()); // 42
}
```
