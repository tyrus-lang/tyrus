```tyrus
import { chmod, FileMode } from "tyrus:fs";

chmod("./file.txt", FileMode.AllRead);
chmod("./file.txt", FileMode.FullOwner);
```
