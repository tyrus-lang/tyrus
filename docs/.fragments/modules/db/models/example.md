```tyrus
@model("users")
@timestamps
export interface User {
    @id
    id: i64;

    @email()
    @unique
    email: string;

    @default("Anonymous")
    displayName: string;

    createdAt: string;
    updatedAt: string;

    @column("team_id")
    @foreignKey("teams", "id")
    teamId: i64?;

    deletedAt: string?;
}
```
