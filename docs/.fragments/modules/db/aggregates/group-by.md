```tyrus
import { db } from "tyrus:db";

interface GroupRow {
    groupId: i64;
    total: i64;
}

const main = (): void => {
    const groups = db.query<GroupRow>("""
        SELECT id AS groupId, COUNT(*) AS total
        FROM db_examples
        GROUP BY groupId
        ORDER BY total DESC
    """, []);
    match (groups) {
        Ok(rows) => { print(rows.length); }
        Err(error) => { printError(error.code); }
    }
};
```
