```tyrus
const size: i32 = 3;
const label = match size {
    1 => "one",
    other => { // [!code error]
        print(other);
    }
};
```

```text
error[E3322]: this arm of the `match` gives no value to `label`
at /src/main.tyr:4:5
    other => {
    ^^^^^
help: write the value after the arrow, as in `pattern => value,`, or end the block with `return`, `throw` or `continue`
```
