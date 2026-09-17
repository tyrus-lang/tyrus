```tyrus
import { NetError, ping, supportsIcmp } from "tyrus:net";

async function measure(): Promise<void> throws NetError {
    if (supportsIcmp()) {
        const milliseconds: u64 = await ping("127.0.0.1", 1000);
        console.log(milliseconds); // 0
    }
}
```
