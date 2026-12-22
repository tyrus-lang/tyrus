```tyrus
import { signal } from "tyrus:web";

export const Greeting = () => {
    const [signedIn, setSignedIn] = signal(false);
    return (
        <section>
            <p>{signedIn ? "Welcome back" : "Please sign in"}</p>
            {signedIn
                ? <button onClick={() => setSignedIn(false)}>Sign out</button>
                : <button onClick={() => setSignedIn(true)}>Sign in</button>}
        </section>
    );
};
```
