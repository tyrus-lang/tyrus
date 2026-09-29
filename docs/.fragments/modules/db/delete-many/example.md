```tyrus
const result = User.deleteMany({ email: { like: "%@example.com" } });
match (result) {
    Ok(value) => { print(value.rowsAffected); }
    Err(error) => { printError(error.code); }
}
```
