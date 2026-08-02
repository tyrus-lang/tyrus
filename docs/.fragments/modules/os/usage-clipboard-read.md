```tyrus
import { clipboardRead } from "tyrus:os";

const clipboard: string? = clipboardRead();
if (clipboard) {
    console.log(clipboard);
}
```
