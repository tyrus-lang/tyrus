```tyrus
interface Row {
    label: string;
    cells: i32[];
}

const main = (): void => {
    let grid = [[1, 2], [3, 4]];
    grid[0][1] += 10;
    grid[1].push(5);
    print(grid); // [[1, 12], [3, 4, 5]]

    let rows: Row[] = [{ label: "a", cells: [0, 0] }];
    rows[0].cells[1] = 7;
    rows[0].label += "!";
    print(rows[0].label, rows[0].cells); // a! [0, 7]
};
```
