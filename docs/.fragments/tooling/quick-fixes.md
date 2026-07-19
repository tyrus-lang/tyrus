```diff
- import { readFileSync, writeFileSync } from "tyrus:fs";
+ import { readFileSync } from "tyrus:fs";

const text: string = readFileSync("README.md", "utf8");
```
