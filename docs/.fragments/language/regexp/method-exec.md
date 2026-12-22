```tyrus
const found: string[]? = /(c)(at)/.exec("a cat");

if (found) {
    print(found[0]); // cat
    print(found[1]); // c
}
```
