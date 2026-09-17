```tyrus
import { readFileSync } from "tyrus:fs";

const readme: string = readFileSync("README.md");
print(readme); // "# project"
```
