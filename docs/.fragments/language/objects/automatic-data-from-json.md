```tyrus
interface User { name: string; }

const result: Result<User, JsonError> = User.fromJson("{\"name\":\"Ada\"}");
match (result) {
    Ok(user) => {
        console.log(user.name); // Ada
    }
    Err(error) => {
        console.error(error.code);
    }
}
```
