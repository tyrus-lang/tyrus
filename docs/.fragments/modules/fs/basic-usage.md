```tyrus
import { readFileSync } from "tyrus:fs";

const readme: string = readFileSync("README.md", "utf8");
console.log(readme); // "# project"
```
