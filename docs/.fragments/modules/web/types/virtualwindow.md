```tyr
import { VirtualWindow } from "tyrus:web";

const window: VirtualWindow = { startIndex: 10, endIndex: 20, offsetY: 400, totalHeight: 4000 };
print(window.endIndex - window.startIndex); // 10
```
