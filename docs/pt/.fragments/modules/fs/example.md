```tyrus
import { readFile, writeFile, mkdir, rm } from "tyrus:fs";

await writeFile("message.txt", "hello from tyrus");
const message: string = await readFile("message.txt");
console.log(message); // "hello from tyrus"

mkdir("subdir");
rm("message.txt");
```
