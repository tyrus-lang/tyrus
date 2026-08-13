```tyrus
import { OsError, allowSleep, preventSleep } from "tyrus:os";

try {
    preventSleep();
    // ... long-running work ...
    allowSleep();
} catch (error: OsError) {
    console.log(`${error.code}: ${error.message}`);
}
```
