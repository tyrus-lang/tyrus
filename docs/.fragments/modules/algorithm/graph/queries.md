```tyrus
console.log(g.hasNode("a"));     // true
console.log(g.hasEdge("a", "b"));  // true
console.log(g.edge("a", "b") ?? 0);  // 1
console.log(g.edge("b", "a") ?? 0);  // 0

console.log(g.degree("a"));  // 2
console.log(g.neighbors("a"));  // ["b", "c"]
```
