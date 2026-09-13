```tyrus
import { sleepAsync, spawn } from "tyrus:task";

async function main(): Promise<void> {
    const abandoned = spawn(async (): Promise<void> => {
        await sleepAsync(60000);
        console.log("never printed");
    });
    console.log("done");
}
```
