```tyrus
interface User { name: string; }

const result: Result<User, JsonError> = User.fromJson("{\"name\":\"Ada\"}");
if (result) {
    const user: User = result;
    console.log(user.name); // Ada
}
```
