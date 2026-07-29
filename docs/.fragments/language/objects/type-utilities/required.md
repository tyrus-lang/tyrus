```tyrus
interface Config {
    host?: string;
    port?: i32;
}

type StrictConfig = Required<Config>;
const cfg: StrictConfig = { host: "localhost", port: 8080 };
```

```tyrus
interface Config {
    host?: string;
    port?: i32;
}

type StrictConfig = Required<Config>;
const cfg: StrictConfig = { host: "localhost" }; // [!code error]
```

```text
error[E0401]: missing required field `port`
  --> src/main.tyr:5:27
   |
 5 | const cfg: StrictConfig = { host: "localhost" };
   |                           ^^^^^^^^^^^^^^^^^^^^^^ field `port` is required
   |
help: add `port` to the object literal
```
