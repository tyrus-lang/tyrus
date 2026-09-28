```tyrus
export @model("users") interface User {
    @id id: i64;
    @column("email_address")
    @unique email: string;
    @default displayName: string;
    @column("team_id")
    @foreignKey("teams", "id")
    teamId: i64?;
    deletedAt: string?;
}
```
