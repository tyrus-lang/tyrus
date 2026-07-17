```tyrus
function capabilityPromise(): Promise<i32> {
    const capability = Promise.withResolvers<i32>();
    capability.resolve(42);
    return capability.promise;
}

async function main(): Promise<void> {
    await Promise.all<i32>([Promise.resolve(20), Promise.resolve(22)]).then((values: i32[]): void => {
        console.log(values[0] + values[1]);
        console.log("assert:", 42);
    });
    await Promise.race<i32>([Promise.resolve(42), Promise.resolve(7)]);
    await Promise.any<i32>([Promise.reject<i32>({ message: "skip" }), Promise.resolve(42)]);
    await Promise.allSettled<i32>([Promise.resolve(42), Promise.reject<i32>({ message: "expected" })]);
    await Promise.reject<i32>({ message: "recover" }).catch((error: Error): i32 => 42);
    await Promise.resolve(42).finally((): void => {
        console.log("cleanup");
        console.log("assert:", "cleanup");
    });
    await capabilityPromise();
}
```
