```tyrus
const net = Graph<i32, f64>();
net.addEdge(1, 2, 1.5);
net.addEdge(2, 3, 2.5);

console.log(net.edge(1, 2) ?? 0.0);  // 1.5
console.log(net.degree(2));          // 1
console.log(net.nodes());            // [1, 2, 3]
```
