```tyrus
const masked: string = "ada@example.com".replace(/@.+$/, "@example.test");
console.log(masked); // ada@example.test
```
