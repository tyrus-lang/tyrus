---
title: Radix
description: Integer formatting and parsing in bases 2, 8, 10, and 16.
---

# Radix

<SignatureBlock>radix.format(value: i64, base: i32): string throws EncodingError</SignatureBlock>

<SignatureBlock>radix.parseI64(text: string, base: i32): i64 throws EncodingError</SignatureBlock>

<SignatureBlock>radix.parseU64(text: string, base: i32): u64 throws EncodingError</SignatureBlock>

Import `radix` from `tyrus:encoding`. `format(value, base)` returns the value in the given base using lowercase digits, with a leading `-` for negative values, and unsigned magnitude. The only supported bases are 2, 8, 10, and 16; anything else throws `EncodingError` with `ERR_ENCODING_INVALID_RADIX`. `parseI64` and `parseU64` reverse the formatting: they accept only lowercase digits, reject any prefix, and never round. `parseI64` allows one leading `-`, rejects `+`, and overflows with `ERR_ENCODING_INPUT_TOO_LARGE`; `parseU64` rejects any sign.

```tyrus
import { radix, EncodingError } from "tyrus:encoding";

const hex: string = radix.format(255, 16);
const parsed: i64 = radix.parseI64("-ff", 16);

print(hex); // ff
print(radix.format(255, 2)); // 11111111
print(radix.format(-255, 8)); // -377
print(parsed); // -255
print(radix.parseI64("255", 10)); // 255

try {
    radix.parseU64("-1", 10);
} catch (error: EncodingError) {
    print(error.code); // ERR_ENCODING_INVALID_RADIX
}
```

`format` and `parse` are exact inverses for every representable value: no sign is invented, no digit is folded, and each base has exactly one canonical spelling that round-trips. Uppercase digits such as `FF` are rejected, and so is any base other than 2, 8, 10, or 16.