```tyrus
import { digest, encodeUtf8, hmac, timingSafeEqual } from "tyrus:crypto";

const data: u8[] = encodeUtf8("hello world");
const hash: u8[] = digest.sha256(data);
const mac: u8[] = hmac.sha256(data, encodeUtf8("webhook-secret"));
const valid: boolean = timingSafeEqual(mac, mac);
```
