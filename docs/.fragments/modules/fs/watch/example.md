```tyrus
import { watch } from "tyrus:fs";

const watcher = watch("./logs");
// ... file changes happen here ...
watcher.close();
```
