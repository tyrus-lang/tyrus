```tyrus
import { cancel, sleep } from "tyrus:tasks";

async function main(): Promise<void> {
    const operation: Promise<void> = sleep(1_000);
    const cancelled: boolean = cancel(operation, "Cancelled by caller");
    console.log(cancelled);
    console.log("assert:", true);

    try {
        await operation;
    } catch (error: Error) {
        console.log(error.message);
        console.log("assert:", "Cancelled by caller");
    }
}
```
