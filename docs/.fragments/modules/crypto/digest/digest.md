```tyrus
import { digest } from "tyrus:crypto";
import { utf8 } from "tyrus:encoding";

const data: u8[] = utf8.encode("hello world");
const hash: u8[] = digest.sha256(data);
```
