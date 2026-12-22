```tyrus
const log = (name: string): i32 => {
    print(name);
    return 1;
};

const later = async (name: string): Promise<i32> => {
    print(name);
    return 2;
};

const sum = (a: i32, b: i32, c: i32): i32 => a + b + c;

const main = async (): Promise<void> => {
    print(sum(log("first"), await later("second"), log("third")));
    // first
    // second
    // third
    // 4
};
```
