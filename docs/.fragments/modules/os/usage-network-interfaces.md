```tyrus
import { NetworkInterface, networkInterfaces } from "tyrus:os";

const interfaces: NetworkInterface[] = networkInterfaces();
print(`${interfaces.length} address(es), ${interfaces[0].name} (${interfaces[0].family})`);
```
