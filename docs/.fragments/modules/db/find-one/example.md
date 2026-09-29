```tyrus
const result = User.findOne({ id: 1 });
match (result) {
    Ok(user) => {
        if (user) {
            const email: string = user.email;
        } else {
            const missing: bool = true;
        }
    }
    Err(error) => {
        const message: string = error.message;
    }
}
```
