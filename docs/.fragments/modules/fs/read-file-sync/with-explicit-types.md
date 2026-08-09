```tyrus
import { readFileSync } from "tyrus:fs";

const path: string = "config.json";
const contents: string = readFileSync(path);

console.log(contents); // "{ ... }"
```
