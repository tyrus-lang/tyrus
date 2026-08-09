```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

const source: string = readFileSync("README.md");
writeFileSync("target/readme-copy.md", source);
```
