```tyrus
import { readFile } from "tyrus:fs";

const readme: string = await readFile("README.md");
console.log(readme); // "# project"
```
