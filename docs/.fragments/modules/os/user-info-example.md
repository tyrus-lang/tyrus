```tyrus
import { UserInfo, userInfo } from "tyrus:os";

const info: UserInfo = userInfo();
console.log(info.username);
console.log(info.homedir);
console.log(info.shell);
```
