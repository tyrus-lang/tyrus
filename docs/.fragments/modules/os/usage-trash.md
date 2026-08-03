```tyrus
import { OsError, trash } from "tyrus:os";

try {
    trash("./stale-report.txt");
} catch (error: OsError) {
    console.log(`${error.code}: ${error.message}`);
}
```
