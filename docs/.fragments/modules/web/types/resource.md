```tyr
import { resource } from "tyrus:web";

const [users] = resource<string[]>(async () => ["Ada"]);
const status: string = users.status;
print(status); // pending
```
