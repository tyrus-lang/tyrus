```tyrus
const email: RegExp = /^([a-z]+)@([a-z]+)\.([a-z]{2,})$/;
const result: string[]? = email.exec("hello@example.com");

if (result) {
    console.log(result[0]); // "hello@example.com"
    console.log(result[1]); // "hello"
}
```
