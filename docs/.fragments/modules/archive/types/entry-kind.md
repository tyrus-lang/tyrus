```tyrus
import { ArchiveEntry, ArchiveEntryKind, ArchiveError, list } from "tyrus:archive";

async function hasLinks(): Promise<boolean> throws ArchiveError {
    const entries: ArchiveEntry[] = await list("./upload.tar");
    return entries.some((entry: ArchiveEntry): boolean => entry.kind === ArchiveEntryKind.Symlink);
}
```
