```tyrus
const pairs: [i32, i32][] = [[1, 2], [3, 4]];
for (const [left, right] of pairs) {
    console.log(left + right); // 3, 7
}

const scores = new Map<string, i32>();
scores.set("ada", 1);
for (const [name, score] of scores.entries()) {
    console.log(name, score); // "ada" 1
}
```
