```tyrus
import { parseIpAddress } from "tyrus:net";

const address = parseIpAddress("not-an-ip");
console.log(address ?? "missing"); // "missing"
```
