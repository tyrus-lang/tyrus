```tyrus
import { NetError, udpBind } from "tyrus:net";

async function openSocket(): Promise<void> throws NetError {
    try {
        await udpBind("127.0.0.1:99999");
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_RESOLVE"
    }
}
```
