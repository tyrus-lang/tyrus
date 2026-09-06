```tyrus
enum Shape {
    Circle(f64),
    Rect(f64, f64),
    Empty,
}

const area = (shape: Shape): f64 => {
    match (shape) {
        Shape.Circle(r) => 3.14159 * r * r;
        Shape.Rect(w, h) => w * h;
        Shape.Empty => 0.0;
    }
    return 0.0;
};

console.log(area(Shape.Circle(2.0)));
// 12.56636
console.log(area(Shape.Rect(3.0, 4.0)));
// 12.0
```
