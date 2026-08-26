```tyrus
interface Config {
    db_host: string;
    db_port: i32;
}

type Cfg = CamelCaseKeys<Config>;
const bad: Cfg = { db_host: "localhost", db_port: 5432 }; // [!code error]
```

```text
error[E0401]: missing required fields `dbHost`, `dbPort`
  --> src/main.tyr:7:22
   |
 7 | const bad: Cfg = { db_host: "localhost", db_port: 5432 };
   |                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ fields use `snake_case` but `CamelCaseKeys` expects `camelCase`
   |
help: rename fields to `dbHost` and `dbPort`
```
