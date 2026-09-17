```tyrus
import { stat } from "tyrus:fs";

const info = stat("./message.txt");
console.log(info.size); // 18
console.log(info.isFile); // true
console.log(info.isDirectory); // false
```
