```tyrus
import { readFile, FsError } from "tyrus:fs";

const main = async (): Promise<void> => {
    match (await readFile("README.md")) {
        Ok(readme) => { print(readme); } // # project
        Err(error) => { printError(error.code); } // ERR_FS_READ_FAILED
    }
};
```
