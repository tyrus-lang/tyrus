```tyrus
import { desktopDir } from "tyrus:os";

const desktop: string? = desktopDir();
if (desktop) {
    console.log(`desktop: ${desktop}`);
}
```
