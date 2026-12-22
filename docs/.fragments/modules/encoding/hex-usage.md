```tyrus
import { EncodingError, hex } from "tyrus:encoding";

const bytes: u8[] = [0xde, 0xad, 0xbe, 0xef];
const encoded: string = hex.encode(bytes);
print(encoded); // deadbeef

match (hex.decode(encoded)) {
    Ok(decoded) => { print(decoded); } // [222, 173, 190, 239]
    Err(error) => { printError(error.code); }
}
```
