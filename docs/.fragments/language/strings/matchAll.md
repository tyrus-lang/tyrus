```tyrus
const text: string = "a1 b2 c3";
const matches: string[][]? = text.matchAll(/[a-z]\d/);
if (matches) {
    for (const found of matches) {
        console.log(found[0]); // "a1", "b2", "c3"
    }
}
```
