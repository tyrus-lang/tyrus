```tyrus
interface ApiConfig {
    dbHost: string;
    dbPort: i32;
}

type Legacy = SnakeCaseKeys<ApiConfig>;
const bad: Legacy = { dbHost: "localhost", dbPort: 5432 }; // [!code error]
```

```text
error[E0401]: missing required fields `db_host`, `db_port`
  --> src/main.tyr:7:24
   |
 7 | const bad: Legacy = { dbHost: "localhost", dbPort: 5432 };
   |                        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ fields use `camelCase` but `SnakeCaseKeys` expects `snake_case`
   |
help: rename fields to `db_host` and `db_port`
```
