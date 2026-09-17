```tyrus
import { styleText } from "tyrus:utils";

console.error(styleText("green", "created"));
console.error(styleText(["bold", "cyan"], "tyrus"));
console.error(styleText.bold.red("failed"));
```
