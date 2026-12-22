```tyrus
import { CryptoError, rand } from "tyrus:crypto";

const id: string = rand.uuidv7();

match (rand.randomInt(1, 100)) {
    Ok(number) => { print(number); } // 42
    Err(error) => { printError(error.code); }
}

match (rand.randomBytes(32)) {
    Ok(bytes) => { print(bytes.length); } // 32
    Err(error) => { printError(error.code); }
}
```
