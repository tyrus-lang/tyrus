```tyrus
function inspect(values: i32[]): void {
    match (values) {
        [] => { console.log("empty"); }
        [value] => { console.log(value); }
        [head, ...tail] => { console.log(head, tail.length); }
    }
}
```
