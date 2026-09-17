```tyrus
import { OsError, trash } from "tyrus:os";

try {
    trash("./stale-report.txt");
} catch (error: OsError) {
    print(`${error.code}: ${error.message}`);
}
```
