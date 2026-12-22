```tyrus
import { signal } from "tyrus:web";

export const Loader = () => {
    const [ready, setReady] = signal(false);
    if (ready) { // [!code warning]
        return <p>Ready</p>;
    }
    return <button onClick={() => setReady(true)}>Load</button>;
};
```
