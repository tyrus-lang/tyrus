```tyrus
const log = (label: string, value: i64): void => {
    console.log(`${label}: ${value}`);
};

const result: void = 42 |> log("answer", %);
```
