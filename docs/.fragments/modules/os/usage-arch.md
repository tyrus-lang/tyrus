```tyrus
import { arch } from "tyrus:os";
import { OsArch } from "tyrus:os";

const currentArch: OsArch = arch();

if (currentArch === OsArch.Aarch64) {
    console.log("running on an ARM64 target");
}
```
