```tyrus
const activeCount = User.count({ active: true });
const allUsersCount = User.count({});
```

Both values have type `Result<u64, DbError>`.
