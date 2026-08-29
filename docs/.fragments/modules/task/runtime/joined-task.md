```tyrus
import { sleep, spawn } from "tyrus:tasks";

async function main(): Promise<void> {
    const handle = spawn(async (): Promise<void> => {
        await sleep(10);
        console.log("finished");
    });
    await handle.join();
}
```
