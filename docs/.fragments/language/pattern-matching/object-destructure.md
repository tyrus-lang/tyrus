```tyrus
interface Point {
    x: f64;
    y: f64;
}

const describe = (point: Point): string => {
    match (point) {
        when ({ x: 0, y: 0 }) => {
            return "Origin";
        }
        when ({ x: 0, y }) => {
            return `On Y-axis at ${y}`;
        }
        when ({ x, y: 0 }) => {
            return `On X-axis at ${x}`;
        }
        when ({ x, y }) => {
            return `Point at (${x}, ${y})`;
        }
    }
};

console.log(describe({ x: 0, y: 5 })); // "On Y-axis at 5"
console.log(describe({ x: 3, y: 0 })); // "On X-axis at 3"
console.log(describe({ x: 1, y: 2 })); // "Point at (1, 2)"
```
