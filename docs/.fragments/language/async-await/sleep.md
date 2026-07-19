```tyrus
import { sleep } from "tyrus:tasks";

async function countdown(): Promise<void> {
    for (let i: i32 = 3; i > 0; i -= 1) {
        console.log(i);
        await sleep(1000);
    }
    console.log("go!");
}

async function main(): Promise<void> {
    await countdown();
}
```
