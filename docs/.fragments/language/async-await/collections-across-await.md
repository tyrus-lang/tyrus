```tyrus
const pause = async (): Promise<void> => {};

const collect = async (count: i32): Promise<Map<string, i32>> => {
    const totals: Map<string, i32> = Map();
    let index = 0;
    while (index < count) {
        await pause();
        totals.set(`key${index}`, index);
        index += 1;
    }
    return totals;
};

const main = async (): Promise<void> => {
    const totals = await collect(3);
    print(totals.size); // 3
};
```
