```tyrus
async function load(step: i32): Promise<void> {
    console.log("named async function completed");
    console.log("assert:", "named async function completed");
    console.log(step);
    console.log("assert:", 2);
}

async function calculate(): Promise<i32> {
    return 42;
}

async function delegateCalculation(): Promise<i32> {
    return await calculate();
}

async function main(): Promise<void> {
    let completed: i32 = 0;
    const label: string = "awaits completed";
    console.log("before awaits");
    console.log("assert:", "before awaits");
    await load(2);
    await delegateCalculation();
    completed += 1;
    console.log("between awaits");
    console.log("assert:", "between awaits");
    await load(2);
    completed += 1;
    console.log("after awaits");
    console.log("assert:", "after awaits");
    console.log(completed);
    console.log("assert:", 2);
    console.log(label);
    console.log("assert:", "awaits completed");
    try {
        const failure: Error = { message: "async failure" };
        await Promise.reject(failure);
    } catch (error: Error) {
        console.log(error.message);
        console.log("assert:", "async failure");
    } finally {
        console.log("async cleanup");
        console.log("assert:", "async cleanup");
    }
}
```
