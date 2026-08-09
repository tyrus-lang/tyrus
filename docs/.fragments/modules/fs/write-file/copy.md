```tyrus
import { readFile, writeFile } from "tyrus:fs";

const source: string = await readFile("README.md");
await writeFile("target/readme-copy.md", source);
```
