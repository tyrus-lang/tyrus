```tyrus
// src/shapes.tyr
export interface Point {
    x: i32;
    y: i32;
}

export enum Shape {
    Dot(Point),
    Empty,
}
```
```tyrus
// src/main.tyr
import * as shapes from "./shapes";

const describe = (shape: shapes.Shape): string => {
    match (shape) {
        shapes.Shape.Dot(point) => `dot at ${point.x}, ${point.y}`;
        shapes.Shape.Empty => "empty";
    }
};

const main = (): void => {
    const origin: shapes.Point = { x: 0, y: 0 };
    print(describe(shapes.Shape.Dot(origin))); // dot at 0, 0
};
```
