```tyrus
const matches: string[][]? = /\w+/.execAll("one two");

if (matches) {
    console.log(matches[0][0]); // one
    console.log(matches[1][0]); // two
}
```
