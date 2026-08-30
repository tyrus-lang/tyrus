```tyrus
function process(): void {
    defer console.log("finished");
    defer { console.log("released"); }
    console.log("working");
}

function transfer(ok: boolean): Result<void, i32> {
    defer console.log("always");
    errdefer { console.log("rollback"); }
    if (!ok) { return Err(1); }
    return Ok();
}
```
