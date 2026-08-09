```tyrus
import { rm } from "tyrus:fs";

rm("temp.txt");
rm("subdir", { recursive: true, force: true });
```
