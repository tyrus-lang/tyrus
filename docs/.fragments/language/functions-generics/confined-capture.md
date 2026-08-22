```tyrus
function main(): void {
    let counter: i32 = 0;
    const bump = (): i32 => {
        counter = counter + 1;
        return counter;
    };

    console.log(bump()); // 1
    console.log(bump()); // 2
    console.log(counter); // 2
}
```
