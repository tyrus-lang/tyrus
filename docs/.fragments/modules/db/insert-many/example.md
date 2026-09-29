```tyrus
const result = User.insertMany([
    { email: "ada@example.com" },
    { email: "grace@example.com" },
]);
match (result) {
    Ok(value) => { print(value.rowsAffected); } // 2
    Err(error) => { printError(error.code); }
}
```
