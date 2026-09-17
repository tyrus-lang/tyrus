```tyrus
import { NetError, resolve } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    try {
        await resolve("invalid.invalid", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_RESOLVE"
    }
}
```
