```tyrus
// src/main.tyr
import { origin } from "./map/point";

const main = (): void => {
  const start = origin();
  print(start.label); // [!code error]
};
```
