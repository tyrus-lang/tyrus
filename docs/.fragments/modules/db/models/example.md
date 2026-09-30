```tyrus
import { Instant } from "tyrus:temporal";

@model("users")
export interface User {
    @id
    id: i64;

    @email()
    @unique
    email: string;

    @default("Anonymous")
    displayName: string;

    @column("team_id")
    @foreignKey("teams", "id")
    teamId: i64?;

    deletedAt: Instant?;
}
```
