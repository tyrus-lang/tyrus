```tyrus
const astronaut: string = "a👨‍🚀é";

for (const cluster of astronaut.graphemes()) {
    console.log(cluster); // "a", "👨‍🚀", "é"
}

console.log(astronaut.chars().length);      // 5 — scalar values
console.log(astronaut.graphemes().length);  // 3 — clusters
```
