```tyrus
import { Match, Switch, VNode } from "tyrus:web";

const Done = (): VNode => <Match when={true}><p>Upload complete</p></Match>; // [!code error]

export const Upload = () => (
    <Switch fallback={<p>Choose a file to upload</p>}>
        <Done />
    </Switch>
);
```
