```tyrus
@test
const testDouble = (): void => {
    assertEqual(double(21), 42);
    assert(double(0) === 0, "doubling zero stays zero");
};

@test
const testParseInt = (): void => {
    assertEqual(parseInt("8080px") ?? -1, 8080);
    assertEqual(Number("nope") ?? -1.0, -1.0);
};
```
