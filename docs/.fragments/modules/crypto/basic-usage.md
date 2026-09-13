```tyrus
import { digest, hmac, timingSafeEqual } from "tyrus:crypto";
import { utf8 } from "tyrus:encoding";

const data: u8[] = utf8.encode("hello world");
const hash: u8[] = digest.sha256(data);
const mac: u8[] = hmac.sha256(data, utf8.encode("webhook-secret"));
const valid: boolean = timingSafeEqual(mac, mac);
```
