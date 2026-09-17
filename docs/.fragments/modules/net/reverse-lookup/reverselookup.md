```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    const name: string = await reverseLookup("127.0.0.1", 1000);
    console.log(name); // "localhost"
}
```
