```tyrus
import { sleepAsync } from "tyrus:task";

async function main(): Promise<void> {
    console.log("before delay");
    await sleepAsync(25);
    console.log("after delay");
}
```
