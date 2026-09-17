```tyrus
import { NetError, tcpConnect } from "tyrus:net";

async function connect(): Promise<void> throws NetError {
    try {
        await tcpConnect("127.0.0.1:1", 100);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_CONNECTION_REFUSED"
    }
}
```
