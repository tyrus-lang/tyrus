```tyrus
import { clipboardRead } from "tyrus:os";

const clipboard: string? = clipboardRead();
if (clipboard) {
    print(clipboard);
}
```
