```tyrus
import { hmac } from "tyrus:crypto";
import { utf8 } from "tyrus:encoding";

const data: u8[] = utf8.encode("message");
const key: u8[] = utf8.encode("secret-key");
const mac: u8[] = hmac.sha256(data, key);
```
