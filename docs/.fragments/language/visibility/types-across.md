```tyrus
// src/map/point.tyr
export interface Point {
  x: i32;
  label: string;
}

export const origin = (): Point => ({ x: 0, label: "origin" });
```

```tyrus
// src/chart/point.tyr
export interface Point {
  value: f64;
}

export const peak = (): Point => ({ value: 9.5 });
```

```tyrus
// src/main.tyr
import { origin, Point as MapPoint } from "./map/point";
import { peak, Point as ChartPoint } from "./chart/point";

const main = (): void => {
  const start: MapPoint = origin();
  const top: ChartPoint = peak();
  print(start.label); // origin
  print(top.value); // 9.5
};
```
