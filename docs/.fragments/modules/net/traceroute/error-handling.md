```tyrus
import { NetError, traceroute } from "tyrus:net";

async function trace(): Promise<void> throws NetError {
    try {
        await traceroute("not-an-address", 1000);
    } catch (error: NetError) {
        print(error.code); // "ERR_NET_INVALID_ADDRESS"
    }
}
```
