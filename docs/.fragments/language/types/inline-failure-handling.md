```tyrus
function render(): Result<void, string> {
    const result = loadUser() onfail {
        console.error(result);
    };

    console.log(result.name);
    return Ok();
}
```
