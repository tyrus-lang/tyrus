```tyrus
import { CryptoError, digest } from "tyrus:crypto";
import { hex, utf8 } from "tyrus:encoding";

const main = (): void => {
    const stream = digest.create("sha256") onfail {
        printError(stream.code);
        return;
    };
    stream.update(utf8.encode("hello "));
    stream.update(utf8.encode("world"));
    match (stream.digest()) {
        Ok(hash) => { print(hex.encode(hash)); } // b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9
        Err(error) => { printError(error.code); }
    }
};
```
