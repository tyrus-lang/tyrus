```tyrus
import { DbError, ExecResult } from "tyrus:db";
import { User } from "./models/User";

async function removeExampleUsers(): Promise<Result<ExecResult, DbError>> {
    const data = await User.deleteMany({ email: { like: "%@example.com" } }) onfail {
        return Err(data);
    };
    return Ok(data);
}
```
