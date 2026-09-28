```tyrus
db.findMany<User>({
    active: true,
    role: { like: "admin%" },
    or: [
        { age: { gte: 18 } },
        { id: { in: [1, 2, 3] } }
    ]
});
```
