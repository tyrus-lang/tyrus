```tyrus
import { FsError, writeFile } from "tyrus:fs";

const main = async (): Promise<void> => {
    match (await writeFile("message.txt", "hello from tyrus")) {
        Ok(_) => { print("write complete"); } // write complete
        Err(error) => { printError(error.code); } // ERR_FS_WRITE_FAILED
    }
};
```
