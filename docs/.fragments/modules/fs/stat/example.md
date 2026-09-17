```tyrus
import { stat } from "tyrus:fs";

const info = stat("./message.txt");
print(info.size); // 18
print(info.isFile); // true
print(info.isDirectory); // false
```
