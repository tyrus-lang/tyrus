```tyrus
import { readFileSync } from "tyrus:fs";

const path: string = "config.json";
const contents: string = readFileSync(path, "utf8");

console.log(contents); // "{ ... }"
```
