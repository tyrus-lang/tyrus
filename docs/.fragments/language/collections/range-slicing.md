```tyrus
const letters: string[] = ["a", "b", "c", "d", "e"];
console.log(letters[1..4]);
// ["b", "c", "d"] -- same as letters.slice(1, 4)
console.log(letters[1..=3]);
// ["b", "c", "d"] -- inclusive of index 3
console.log(letters[2..]);
// ["c", "d", "e"]
console.log(letters[..3]);
// ["a", "b", "c"]
console.log(letters[..]);
// ["a", "b", "c", "d", "e"]
```
