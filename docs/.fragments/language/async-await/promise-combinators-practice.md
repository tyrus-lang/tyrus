```tyrus
import { sleepAsync } from "tyrus:task";

async function fetchWithTimeout(url: string, timeoutMs: u64): Promise<string> {
    const fetchOp = async (): Promise<string> => {
        // Simulated fetch
        return `data from ${url}`;
    };

    const timeoutOp = async (): Promise<string> => {
        await sleepAsync(timeoutMs);
        throw { message: `timeout after ${timeoutMs}ms`, code: "ERR_TIMEOUT" };
    };

    return await Promise.race<string>([fetchOp(), timeoutOp()]);
}

async function main(): Promise<void> {
    const data: string = await fetchWithTimeout("api.example.com", 5000);
    console.log(data); // "data from api.example.com"
}
```
