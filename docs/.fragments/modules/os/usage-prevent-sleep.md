```tyrus
import { OsError, allowSleep, preventSleep } from "tyrus:os";

try {
    preventSleep();
    // ... long-running work ...
    allowSleep();
} catch (error: OsError) {
    print(`${error.code}: ${error.message}`);
}
```
