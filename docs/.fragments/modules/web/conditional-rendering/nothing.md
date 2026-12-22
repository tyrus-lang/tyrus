```tyrus
import { signal } from "tyrus:web";

export const Inbox = () => {
    const [unread, setUnread] = signal(3);
    return (
        <header>
            {unread > 0 ? <span>{unread} unread</span> : <></>}
            <button onClick={() => setUnread(0)}>Mark all as read</button>
        </header>
    );
};
```
