```tyrus
const phrase: string = "hello world example";
const pascal: string = phrase.toPascalCase(); // "HelloWorldExample"

const snake: string = "hello_world_example";
const result: string = snake.toPascalCase(); // "HelloWorldExample"
```

::: danger error
```tyrus
const flag: boolean = true;
const pascal: string = flag.toPascalCase(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:28
   |
 2 | const pascal: string = flag.toPascalCase();
   |                        ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
