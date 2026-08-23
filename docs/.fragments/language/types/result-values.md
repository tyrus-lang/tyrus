```tyrus
function loadUser(): Result<User, string> {
    return fetchUser();
}

function render(): Result<void, string> {
    const user = loadUser()?;
    console.log(user.name);
    
    return;
}

function explicit(): Result<string, string> {
    return Ok("ready");
}
```
