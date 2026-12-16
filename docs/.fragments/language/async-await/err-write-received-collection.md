```tyrus
const fill = async (totals: Map<string, i32>): Promise<void> => {
    totals.set("a", 1); // [!code error]
};
```
