```tyrus
import { diskUsage } from "tyrus:fs";

const usage = diskUsage(".");
console.log(usage.total); // e.g. 500107862016
console.log(usage.used); // e.g. 250053931008
console.log(usage.free); // e.g. 249850901760
```
