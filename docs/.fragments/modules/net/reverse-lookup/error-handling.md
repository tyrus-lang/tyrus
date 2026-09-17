```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    try {
        await reverseLookup("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_RESOLVE"
    }
}
```
