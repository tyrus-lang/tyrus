```tyrus
import { db } from "tyrus:db";

interface GroupRow {
    groupId: i64;
    total: i64;
}

const main = (): void => {
    const minimumTotal: i64 = 1;
    const groups = db.query<GroupRow>("""
        SELECT id AS groupId, COUNT(*) AS total
        FROM db_examples
        GROUP BY groupId
        HAVING total > ?
        ORDER BY total DESC
    """, [minimumTotal]);
    match (groups) {
        Ok(rows) => { print(rows.length); }
        Err(error) => { printError(error.code); }
    }
};
```
