```tyrus
const result = User.updateOne({ id: 1 }, { email: "ada@example.com" });
match (result) {
    Ok(value) => { print(value.rowsAffected); } // 1
    Err(error) => { printError(error.code); }
}
```
