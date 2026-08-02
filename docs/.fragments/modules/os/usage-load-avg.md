```tyrus
import { loadAvg } from "tyrus:os";

const load: f64[] = loadAvg();
console.log(`1m ${load[0]}, 5m ${load[1]}, 15m ${load[2]}`);
```
