```tyrus
import { User } from "./models/User";

User.findMany({
    active: true,
    role: { like: "admin%" },
    or: [
        { age: { gte: 18 } },
        { id: { in: [1, 2, 3] } }
    ]
});
```
