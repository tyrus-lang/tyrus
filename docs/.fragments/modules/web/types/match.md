```tyr
import { Match, Switch, signal } from "tyrus:web";

export const Status = () => {
    const [ready, setReady] = signal(false);
    return (
        <Switch fallback={<button onClick={() => setReady(true)}>Load</button>}>
            <Match when={ready}><p>Ready</p></Match>
        </Switch>
    );
};
```
