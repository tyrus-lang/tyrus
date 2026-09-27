```tyrus
import { db } from "tyrus:db";

interface ExampleWithRole {
    label: string;
    title: string?;
}

const main = (): void => {
    const rows = db.query<ExampleWithRole>("SELECT e.label AS label, r.title AS title FROM db_examples AS e LEFT JOIN db_example_roles AS r ON e.id = r.id ORDER BY e.id", []);
    match (rows) {
        Ok(value) => {
            for (const row of value) {
                print(row.title ?? "No role");
            }
        }
        Err(error) => { printError(error.code); }
    }
};
```
