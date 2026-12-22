```tyrus
import { mime } from "tyrus:fs";

print(mime("file.txt") ?? "unknown"); // text/plain
print(mime("image.png") ?? "unknown"); // image/png
print(mime("file.xyz") ?? "unknown"); // unknown
```
