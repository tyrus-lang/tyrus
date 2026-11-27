```tyr
import { NetworkInfo } from "tyrus:web";

const network: NetworkInfo = { effectiveType: "4g", downlink: 10.0, rtt: 50, saveData: false };
print(network.effectiveType); // 4g
```
