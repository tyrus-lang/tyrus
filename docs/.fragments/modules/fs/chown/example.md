```tyrus
import { chown } from "tyrus:fs";

// chown requires appropriate privileges
chown("./file.txt", 1000, 1000);
```
