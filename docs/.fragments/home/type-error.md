```tyrus
const maxUsers: u32 = "100"; // [!code error]
let retries: u32 = 3; // [!code warning]
console.log(retries);
```

```shell
error[E0308]: expected `u32`, found `string`
warning[prefer-const]: `retries` is never reassigned
```
