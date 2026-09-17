```tyrus
import { cancel, sleep } from "tyrus:tasks";

async function main(): Promise<void> {
    const operation: Promise<void> = sleep(1_000);
    const cancelled: boolean = cancel(operation, "Cancelled by caller");
    print(cancelled);
    print("assert:", true);

    try {
        await operation;
    } catch (error: Error) {
        print(error.message);
        print("assert:", "Cancelled by caller");
    }
}
```
