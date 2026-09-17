```tyrus
for (const node of g.nodes()) {
    console.log(node);
}

for (const [source, target, weight] of g.edges()) {
    console.log(source, "->", target, "(", weight, ")");
}
```
