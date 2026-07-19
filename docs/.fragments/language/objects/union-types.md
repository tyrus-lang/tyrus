```tyrus
type Shape =
    | { kind: "circle"; radius: f64 }
    | { kind: "square"; size: f64 }
    | { kind: "rect"; width: f64; height: f64 };

const printShape = (shape: Shape): void => {
    if (shape.kind === "circle") {
        console.log(shape.radius); // radius value
    } else if (shape.kind === "square") {
        console.log(shape.size); // size value
    } else {
        console.log(shape.width); // width value
        console.log(shape.height); // height value
    }
};
```
