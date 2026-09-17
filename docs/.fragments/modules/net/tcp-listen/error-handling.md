```tyrus
import { NetError, tcpListen } from "tyrus:net";

async function listen(): Promise<void> throws NetError {
    try {
        await tcpListen("127.0.0.1:99999", 1000);
    } catch (error: NetError) {
        print(error.code); // "ERR_NET_RESOLVE"
    }
}
```
