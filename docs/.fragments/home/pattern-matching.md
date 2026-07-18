```tyrus
type Shape =
    | { kind: "circle"; radius: f64 }
    | { kind: "square"; size: f64 }
    | { kind: "rect"; width: f64; height: f64 };

const area = (shape: Shape): f64 => {
    match (shape) {
        when ({ kind: "circle", radius }) => {
            return 3.14159 * radius * radius;
        }
        when ({ kind: "square", size }) => {
            return size * size;
        }
        when ({ kind: "rect", width, height }) => {
            return width * height;
        }
    }
};
```
