```tyrus
import { OsError, openUrl } from "tyrus:os";

try {
    openUrl("https://example.com");
} catch (error: OsError) {
    print(`${error.code}: ${error.message}`);
}
```
