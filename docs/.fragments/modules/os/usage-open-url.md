```tyrus
import { OsError, openUrl } from "tyrus:os";

try {
    openUrl("https://example.com");
} catch (error: OsError) {
    console.log(`${error.code}: ${error.message}`);
}
```
