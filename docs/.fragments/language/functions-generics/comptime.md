```tyrus
interface BuildInfo {
    label: string;
    values: i32[];
}

comptime function build(): BuildInfo {
    return {
        label: `ready`,
        values: [20, 22],
    };
}

comptime const offset = (): i32 => 2;

const info: BuildInfo = comptime(build());
const answer: i32 = comptime(info.values[0] + info.values[1] + offset());

const main = (): void => {
    console.log(answer); // 44
    console.log(build().label); // the function remains callable at runtime
};
```
