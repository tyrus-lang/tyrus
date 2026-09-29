```tyrus
const result = User.updateMany({ email: { like: "%@example.com" } }, { displayName: "Member" });
match (result) {
    Ok(value) => { print(value.rowsAffected); }
    Err(error) => { printError(error.code); }
}
```
