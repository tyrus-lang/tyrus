```tyrus
import { mime } from "tyrus:fs";

console.log(mime("file.txt")); // "text/plain"
console.log(mime("image.png")); // "image/png"
console.log(mime("file.xyz")); // null
```
