```tyrus
import { whoami } from "tyrus:os";

const realName: string? = whoami();
if (realName) {
    console.log(`hello, ${realName}`);
}
```
