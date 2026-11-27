```tyr
import { VirtualForProps } from "tyrus:web";

const listOptions: VirtualForProps = {
    each: [{ id: 1, label: "First" }],
    itemHeight: 36,
    height: 360,
    keyBy: "id",
    overscan: 4,
};
print(listOptions.itemHeight); // 36
```
