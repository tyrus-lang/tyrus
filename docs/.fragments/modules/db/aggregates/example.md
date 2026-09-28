```tyrus
import { db } from "tyrus:db";

interface CountRow {
    total: i64;
}

interface StatsRow {
    sum: i64?;
    average: f64?;
    minimum: i64?;
    maximum: i64?;
}

interface GroupRow {
    groupId: i64;
    total: i64;
}

const main = (): void => {
    const count = db.query<CountRow>("SELECT COUNT(*) AS total FROM db_examples", []);
    match (count) {
        Ok(rows) => { print(rows[0].total); }
        Err(error) => { printError(error.code); }
    }

    const stats = db.query<StatsRow>("""
        SELECT SUM(id) AS sum,
               AVG(id) AS average,
               MIN(id) AS minimum,
               MAX(id) AS maximum
        FROM db_examples
    """, []);
    match (stats) {
        Ok(rows) => { print(rows[0].average ?? 0.0); }
        Err(error) => { printError(error.code); }
    }

    const groups = db.query<GroupRow>("SELECT id AS groupId, COUNT(*) AS total FROM db_examples GROUP BY groupId ORDER BY total DESC", []);
    match (groups) {
        Ok(rows) => { print(rows.length); }
        Err(error) => { printError(error.code); }
    }
};
```
