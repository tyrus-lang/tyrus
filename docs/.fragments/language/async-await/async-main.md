```rsts
async function load(): Promise<void> {
    console.log("named async function completed");
    console.log("assert:", "named async function completed");
}

async function main(): Promise<void> {
    let completed: i32 = 0;
    console.log("before awaits");
    console.log("assert:", "before awaits");
    await load();
    completed += 1;
    console.log("between awaits");
    console.log("assert:", "between awaits");
    await load();
    completed += 1;
    console.log("after awaits");
    console.log("assert:", "after awaits");
    console.log(completed);
    console.log("assert:", 2);
}
```
