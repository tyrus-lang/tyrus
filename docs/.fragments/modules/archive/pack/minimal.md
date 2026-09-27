```tyrus
import { ArchiveError, pack } from "tyrus:archive";

async function packRelease(): Promise<void> throws ArchiveError {
    await pack("./release", "./release.tar.gz");
}
```
