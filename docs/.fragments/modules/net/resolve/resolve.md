```tyrus
import { NetError, resolve } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    const addresses: string[] = await resolve("localhost", 1000);
    console.log(addresses.length); // 1
}
```
