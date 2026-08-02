```tyrus
import { freeMem } from "tyrus:os";

const free: u64 = freeMem();
console.log(`${free} bytes free`);
```
