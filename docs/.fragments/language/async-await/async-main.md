```rsts
async function load(): Promise<void> {
    console.log("named async function completed");
    console.log("assert:", "named async function completed");
}

async function main(): Promise<void> {
    await load();
    console.log("await resumed main");
    console.log("assert:", "await resumed main");
}
```
