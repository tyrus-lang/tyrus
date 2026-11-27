```tyr
import { Suspense } from "tyrus:web";

const UserDetails = () => <p>User profile</p>;

export const UserPanel = () => (
    <Suspense fallback={<p>Loading user</p>}>
        <UserDetails />
    </Suspense>
);
```
