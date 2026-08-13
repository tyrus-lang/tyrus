```tyrus
import { exists, readFileSync } from "tyrus:fs";

const path: string = "config.json";
if (exists(path)) {
    const config: string = readFileSync(path);
    console.log(config);
}
```
