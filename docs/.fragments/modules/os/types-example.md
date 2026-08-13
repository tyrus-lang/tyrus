```tyrus
import { arch, platform } from "tyrus:os";
import { OsArch, OsPlatform } from "tyrus:os";

const currentPlatform: OsPlatform = platform();
const currentArch: OsArch = arch();

console.log(currentPlatform === OsPlatform.Linux);
console.log(currentArch === OsArch.X86_64);
```
