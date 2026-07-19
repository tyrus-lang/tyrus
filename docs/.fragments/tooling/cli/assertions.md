```tyrus
const double = (n: i32): i32 => n * 2;

const alwaysRejects = (): void throws string => {
    throw "insufficient funds";
};

@test
const testDouble = (): void => {
    assert(double(0) === 0, "doubling zero stays zero");
    assertEqual(double(21), 42);
};

@test
const testThrows = (): void => {
    assertThrows(alwaysRejects);
    assertThrows(alwaysRejects, "insufficient funds");
};
```
