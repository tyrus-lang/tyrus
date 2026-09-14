```tyrus
async function main(): Promise<void> {
    const results: PromiseSettledResult<i32>[] = await Promise.allSettled<i32>([
        Promise.resolve(42),
        Promise.reject<i32>({ message: "expected failure", code: "ERR_EXPECTED_FAILURE" }),
    ]);

    for (const result of results) {
        if (result.status === "fulfilled") {
            console.log(`resolved: ${result.value}`); // "resolved: 42"
        } else {
            console.log(`rejected: ${result.reason.message}`); // "rejected: expected failure"
        }
    }
}
```
