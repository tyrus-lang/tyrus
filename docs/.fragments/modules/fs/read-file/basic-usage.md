```tyrus
import { readFile } from "tyrus:fs";

const readme: string = await readFile("README.md");
print(readme); // "# project"
```
