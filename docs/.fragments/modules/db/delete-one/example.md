```tyrus
const result = User.deleteOne({ id: 1 });
match (result) {
    Ok(value) => { print(value.rowsAffected); } // 1
    Err(error) => { printError(error.code); }
}
```
