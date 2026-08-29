```tyrus
import { sleepAsync } from "tyrus:task";

async function countdown(): Promise<void> {
    for (let i: i32 = 3; i > 0; i -= 1) {
        console.log(i);
        await sleepAsync(1000);
    }
    console.log("go!");
}

async function main(): Promise<void> {
    await countdown();
}
```
