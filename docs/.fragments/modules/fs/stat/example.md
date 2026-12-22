```tyrus
import { FileStats, FsError, stat } from "tyrus:fs";

match (stat("./message.txt")) {
    Ok(info) => {
        print(info.size); // 18
        print(info.isFile); // true
        print(info.isDirectory); // false
    }
    Err(error) => { printError(error.code); }
}
```
