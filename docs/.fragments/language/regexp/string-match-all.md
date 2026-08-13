```tyrus
const matches: string[][]? = "one two".matchAll(/\w+/);

if (matches) {
    console.log(matches[1][0]); // two
}
```
