```tyrus
import { userInfo } from "tyrus:os";

const info: UserInfo = userInfo();
console.log(`${info.username} (${info.shell})`);
```
