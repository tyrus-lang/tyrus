```tyrus
import { EncodingError, radix } from "tyrus:encoding";

print(radix.format(255, 16)); // ff
print(radix.format(255, 2)); // 11111111
print(radix.format(-255, 8)); // -377

const show = (parsed: Result<i64, EncodingError>): void => {
    match (parsed) {
        Ok(value) => { print(value); }
        Err(error) => { printError(error.code); }
    }
};

show(radix.parseI64("-ff", 16)); // -255
show(radix.parseI64("255", 10)); // 255
show(radix.parseI64("xyz", 10)); // ERR_ENCODING_INVALID_RADIX
```
