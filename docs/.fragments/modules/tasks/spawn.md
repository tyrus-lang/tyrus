```tyrus
import { spawn } from "tyrus:tasks";

async function main(): Promise<void> {
    const handle = spawn(async (): Promise<i32> => {
        return 42;
    });
    const value = await handle.join();
    console.log(value);
    console.log("assert:", 42);
}
```
