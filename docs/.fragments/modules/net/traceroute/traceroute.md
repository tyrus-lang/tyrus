```tyrus
import { NetError, supportsIcmp, traceroute } from "tyrus:net";

async function trace(): Promise<void> throws NetError {
    if (supportsIcmp()) {
        const hops: string[] = await traceroute("127.0.0.1", 1000);
        console.log(hops.length); // 1
    }
}
```
