```typescript
import { DbError, db } from "tyrus:db";
import { User } from "./models/User";

async function renameUser(id: i64): Promise<Result<boolean, DbError>> {
    const transaction = await db.beginTransaction() onfail {
        return Err(transaction);
    };
    const updated = await User.updateOne({ id }, { name: "Grace" }, { transaction }) onfail {
        return Err(updated);
    };
    const users = await User.findMany({ id }, { transaction }) onfail {
        return Err(users);
    };
    print(users[0].name);
    const committed = await db.commitTransaction(transaction) onfail {
        return Err(committed);
    };
    return Ok(committed);
}
```
