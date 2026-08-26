```tyrus
const phrase: string = "hello world example";
const snake: string = phrase.toSnakeCase(); // "hello_world_example"

const camel: string = "HelloWorldExample";
const result: string = camel.toSnakeCase(); // "hello_world_example"
```

::: danger error
```tyrus
const flag: boolean = true;
const snake: string = flag.toSnakeCase(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:28
   |
 2 | const snake: string = flag.toSnakeCase();
   |                        ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
