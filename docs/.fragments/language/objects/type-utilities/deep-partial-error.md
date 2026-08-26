```tyrus
interface Config {
    db: {
        host: string;
        port: i32;
    };
    active: boolean;
}

type ConfigPatch = DeepPartial<Config>;
const bad: ConfigPatch = { db: { host: 42 } }; // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:7:34
   |
 7 | const bad: ConfigPatch = { db: { host: 42 } };
   |                                  ^^^^ expected `string`, found `i32`
   |
help: change the value to a string literal
```
