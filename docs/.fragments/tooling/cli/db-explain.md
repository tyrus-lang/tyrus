```sh
printf '%s\n' 'SELECT COUNT(*) AS total FROM db_examples WHERE id >= ?' | tyrus db explain-sql
```

```text
SQL: SELECT COUNT (*) AS total FROM db_examples WHERE id >= ?
Parameters:
  ?1: i64 (value hidden)
Result fields:
  total: i64
```
