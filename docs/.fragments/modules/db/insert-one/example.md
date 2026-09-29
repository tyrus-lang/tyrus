```tyrus
import { DbError, ExecResult } from "tyrus:db";
import { User } from "./models/User";

async function createUser(): Promise<Result<ExecResult, DbError>> {
    const data = await User.insertOne({ email: "ada@example.com" }) onfail {
        return Err(data);
    };
    return Ok(data);
}
```
