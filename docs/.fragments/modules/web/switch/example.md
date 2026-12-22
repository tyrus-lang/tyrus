```tyrus
import { Match, Switch, signal } from "tyrus:web";

export const Upload = () => {
    const [status, setStatus] = signal("idle");
    return (
        <section>
            <Switch fallback={<p>Choose a file to upload</p>}>
                <Match when={status === "uploading"}><p>Uploading...</p></Match>
                <Match when={status === "done"}><p>Upload complete</p></Match>
                <Match when={status === "failed"}><p>The upload failed</p></Match>
            </Switch>
            <button onClick={() => setStatus("uploading")}>Upload</button>
        </section>
    );
};
```
