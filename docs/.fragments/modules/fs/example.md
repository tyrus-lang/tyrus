```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

writeFileSync("message.txt", "hello from tyrus", "utf8");
const message: string = readFileSync("message.txt", "utf8");

console.log(message); // "hello from tyrus"
```
