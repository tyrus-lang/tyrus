```tyrus
import { cp } from "tyrus:fs";

cp("source.txt", "dest.txt");
cp("srcdir", "destdir", { recursive: true });
```
