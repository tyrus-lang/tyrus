```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

const source: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", source, "utf8");
```
