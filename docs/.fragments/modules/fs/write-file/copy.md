```tyrus
import { FsError, readFile, writeFile } from "tyrus:fs";

const main = async (): Promise<void> => {
    const source = await readFile("README.md") onfail {
        printError(source.code); // ERR_FS_READ_FAILED
        return;
    };

    match (await writeFile("target/readme-copy.md", source)) {
        Ok(_) => { print("copy complete"); } // copy complete
        Err(error) => { printError(error.code); } // ERR_FS_WRITE_FAILED
    }
};
```
