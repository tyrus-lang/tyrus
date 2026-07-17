```tyrus
import { sleep } from "tyrus:tasks";

async function main(): Promise<void> {
    console.log("before sleep");
    console.log("assert:", "before sleep");
    await sleep(25);
    console.log("after sleep");
    console.log("assert:", "after sleep");
}
```
