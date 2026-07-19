```tyrus
import { readFileSync } from "tyrus:fs";

import { add } from "./math";

const result = {
    value: add(1, 2),
    source: readFileSync("README.md", "utf8"),
};
```
