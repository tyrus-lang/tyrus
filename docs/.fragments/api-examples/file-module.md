```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

const contents: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", contents, "utf8");
```
