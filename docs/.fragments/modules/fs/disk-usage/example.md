```tyrus
import { DiskUsage, FsError, diskUsage } from "tyrus:fs";

match (diskUsage(".")) {
    Ok(usage) => {
        print(usage.total); // e.g. 500107862016
        print(usage.used); // e.g. 250053931008
        print(usage.free); // e.g. 249850901760
    }
    Err(error) => { printError(error.code); }
}
```
