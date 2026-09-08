```tyrus
import { cancel, sleepAsync } from "tyrus:task";

const transfer = async (): Promise<void> => {
    try {
        await sleepAsync(1_000);
    } catch (error: Error) {
        // A cancellation never arrives here.
        console.log("failed");
    } finally {
        console.log("released");
        console.log("assert:", "released");
    }
};

const main = async (): Promise<void> => {
    const running: Promise<void> = transfer();
    await sleepAsync(50);
    const asked: boolean = cancel(running, "Cancelled by caller");
    console.log(asked);
    console.log("assert:", true);

    try {
        // Returns once `transfer` has finished releasing what it held.
        await running;
    } catch (error: Error) {
        console.log(error.message);
        console.log("assert:", "Cancelled by caller");
    }
};
```
