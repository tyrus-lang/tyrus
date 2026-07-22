```tyrus
interface Snapshot {
    count: i32;
    label: string;
    tags: string[];
    note?: string;
}

async function refresh(): Promise<void> {
    let snapshot: Snapshot = { count: 1, label: "first", tags: ["static"] };
    await Promise.resolve();
    snapshot.count = 2;
    snapshot = {
        count: 3,
        label: "second".toUpperCase(),
        tags: "owned,array".split(","),
        note: "present".toUpperCase(),
    };
    await Promise.resolve();
    console.log(snapshot.label);
}
```
