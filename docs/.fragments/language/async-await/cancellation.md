```tyrus
import { cancel, sleep } from "tyrus:tasks";

async function longRunning(): Promise<string> {
    await sleep(5000);
    return "done";
}

async function main(): Promise<void> {
    const pending: Promise<string> = longRunning();
    const wasCancelled: boolean = cancel(pending, "user abort");
    console.log(wasCancelled); // true

    try {
        const result: string = await pending;
    } catch (error: Error) {
        console.error(error.message); // "user abort"
    }
}
```
