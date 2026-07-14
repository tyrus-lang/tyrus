```rsts
import { sha256, hmacSha256, encodeUtf8, timingSafeEqual } from "rsts:crypto";

const data = "hello world";
const hash: u8[] = sha256(data);
console.log(hash.toString("hex"));

const key = encodeUtf8("secret");
const mac: u8[] = hmacSha256(data, key);
console.log(mac.toString("hex"));
```
