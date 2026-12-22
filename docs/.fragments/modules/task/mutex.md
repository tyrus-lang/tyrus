```tyrus
import { Mutex, spawn } from "tyrus:task";

interface Totals {
    requests: u32;
    paths: string[];
}

// A module constant is the same lock for every task that uses it.
const totals = Mutex<Totals>({ requests: 0, paths: [] });

async function record(path: string): Promise<void> {
    // `guard.value` reads and writes the protected value in place; the lock
    // releases when the block that declares `guard` ends.
    const guard = await totals.lock();
    guard.value.requests += 1;
    guard.value.paths.push(path);
}

async function main(): Promise<void> {
    const first = spawn(async (): Promise<void> => await record("/users"));
    const second = spawn(async (): Promise<void> => await record("/health"));
    await first.join();
    await second.join();

    const seen = await totals.lock();
    print(seen.value.requests, seen.value.paths.length); // 2 2
}
```
