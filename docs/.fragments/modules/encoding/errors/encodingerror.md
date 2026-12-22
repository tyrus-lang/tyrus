```tyrus
import { EncodingError, utf8 } from "tyrus:encoding";

const invalid: u8[] = [255];

match (utf8.decode(invalid)) {
    Ok(text) => { print(text); }
    Err(error) => { printError(error.code); } // ERR_ENCODING_INVALID_UTF8
}
```
