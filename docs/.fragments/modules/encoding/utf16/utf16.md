```tyrus
import { EncodingError, utf16 } from "tyrus:encoding";

const units: u16[] = utf16.encode("A😀");
const littleEndian: u8[] = utf16.encodeLE("A😀");
const bigEndian: u8[] = utf16.encodeBE("A😀");
const malformed: u16[] = [55296];

const show = (decoded: Result<string, EncodingError>): void => {
    match (decoded) {
        Ok(text) => { print(text); }
        Err(error) => { printError(error.code); }
    }
};

show(utf16.decode(units)); // A😀
show(utf16.decodeLE(littleEndian)); // A😀
show(utf16.decodeBE(bigEndian)); // A😀
show(utf16.decode(malformed)); // ERR_ENCODING_INVALID_UTF16
print(utf16.decodeLossy(malformed)); // �
```
