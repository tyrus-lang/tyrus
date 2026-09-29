```tyrus
const result = User.insertOne({ email: "ada@example.com" });
match (result) {
    Ok(value) => { print(value.rowsAffected); } // 1
    Err(error) => { printError(error.code); }
}
```
