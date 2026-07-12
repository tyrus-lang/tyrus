```rsts
async function load(): Promise<void> {
    console.log("named async function completed");
    console.log("assert:", "named async function completed");
}

async function main(): Promise<void> {
    console.log("before awaits");
    console.log("assert:", "before awaits");
    await load();
    console.log("between awaits");
    console.log("assert:", "between awaits");
    await load();
    console.log("after awaits");
    console.log("assert:", "after awaits");
}
```
