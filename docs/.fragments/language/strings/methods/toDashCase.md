```tyrus
const phrase: string = "hello world example";
const dashed: string = phrase.toDashCase(); // "hello-world-example"

const camel: string = "HelloWorldExample";
const result: string = camel.toDashCase(); // "hello-world-example"
```

::: danger error
```tyrus
const flag: boolean = true;
const dashed: string = flag.toDashCase(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:28
   |
 2 | const dashed: string = flag.toDashCase();
   |                        ^^^^ expected `string`, found `boolean`
   |
help: call `.toString()` first to convert `boolean` to `string`
```
:::
