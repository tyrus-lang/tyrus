```tyrus
interface SignupInput {
    @minLength(3)
    name: string;

    @email()
    primaryEmail: string;

    @min(18)
    age: i32;
}

app.post("/users", {
    body: SignupInput,
    handler: async (req) => {
        const input = req.body;  // already validated
        return reply.status(201).send(createUser(input));
    }
});
```
