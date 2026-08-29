```tyrus
import { sleep, spawn } from "tyrus:tasks";

async function main(): Promise<void> {
    const abandoned = spawn(async (): Promise<void> => {
        await sleep(60000);
        console.log("never printed");
    });
    console.log("done");
}
```
