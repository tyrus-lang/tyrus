```tyr
import { Match, Switch } from "tyrus:web";

export const Status = () => (
    <Switch fallback={<p>Unknown</p>}>
        <Match when={true}><p>Ready</p></Match>
    </Switch>
);
```
