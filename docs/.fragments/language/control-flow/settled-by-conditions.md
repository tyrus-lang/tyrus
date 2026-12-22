```tyrus
interface Circle {
    kind: "circle";
    radius: i32;
}

interface Label {
    kind: "label";
    text: string;
}

const describe = (shape: Circle | Label, prefix?: string): string => {
    if (shape.kind === "label" && prefix) {
        return prefix + shape.text;
    }

    if (shape.kind === "circle") {
        return `radius ${shape.radius}`;
    }

    return shape.text;
};

const next = (count: i32): i32? => {
    if (count > 1) {
        return count - 1;
    }

    return;
};

const main = (): void => {
    print(describe({ kind: "circle", radius: 3 })); // radius 3
    print(describe({ kind: "label", text: "title" }, "a ")); // a title

    let left: i32? = 3;

    while (left) {
        print(left * 10); // 30, 20, 10
        left = next(left);
    }

    print(left ?? 0); // 0
};
```
