```tyrus
const match: string[]? = /(c)(at)/.exec("a cat");

if (match) {
    console.log(match[0]); // cat
    console.log(match[1]); // c
}
```
