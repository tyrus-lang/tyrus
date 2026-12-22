```tyrus
import { EncodingError, utf8 } from "tyrus:encoding";

const bytes: u8[] = utf8.encode("hello 🌍");
const malformed: u8[] = [255];

match (utf8.decode(bytes)) {
    Ok(text) => { print(text); } // hello 🌍
    Err(error) => { printError(error.code); }
}
print(utf8.decodeLossy(malformed)); // �
```
