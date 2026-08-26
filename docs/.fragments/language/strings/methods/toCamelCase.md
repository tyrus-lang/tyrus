```tyrus
const phrase: string = "hello world example";
const camel: string = phrase.toCamelCase(); // "helloWorldExample"

const pascal: string = "HelloWorldExample";
const result: string = pascal.toCamelCase(); // "helloWorldExample"
```

::: danger error
```tyrus
const flag: boolean = true;
const camel: string = flag.toCamelCase(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:28
   |
 2 | const camel: string = flag.toCamelCase();
   |                        ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
