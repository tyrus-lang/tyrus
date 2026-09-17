```tyrus
import { NetError, ping } from "tyrus:net";

async function measure(): Promise<void> throws NetError {
    try {
        await ping("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_INVALID_ADDRESS"
    }
}
```
