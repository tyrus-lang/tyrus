```tyrus
import { add } from "./math";
import { readFileSync } from "tyrus:fs";
const result = { value:add(1,2),source:readFileSync("README.md","utf8") };
```
