```tyrus
import { readFile } from "tyrus:fs";

const path: string = "config.json";
const contents: string = await readFile(path);

console.log(contents); // "{ ... }"
```
