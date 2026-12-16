```tyrus
const main = (): void => {
    const listed: i32[] = [1, 2, 2];
    const distinct = Set(listed);
    print(distinct.size); // 2
    print(Set(listed).has(2)); // true

    const entries: [string, i32][] = [["a", 1], ["b", 2]];
    const totals = Map(entries);
    print(totals.get("b") ?? 0); // 2
};
```
