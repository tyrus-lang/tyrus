```tyrus
const doubled = g.mapEdges((w: i32): i32 => w * 2);
console.log(doubled.edge("b", "c") ?? 0);  // 4

const upper = g.mapNodes((n: string): string => n.toUpperCase());
console.log(upper.hasNode("A"));  // true
console.log(upper.edge("A", "C") ?? 0);  // 6

const reversed = g.reverse();
console.log(reversed.hasEdge("c", "b"));  // true
console.log(reversed.hasEdge("b", "c"));  // false
```
