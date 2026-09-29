```sh
# Replace `add_users` with a descriptive name for this migration.
tyrus db migrate create add_users
# Edit db/migrations/0001_add_users.sql before applying it.
tyrus db migrate status
tyrus db migrate apply
tyrus db introspect
# Replace `default_roles` with a descriptive name for this seed.
tyrus db seed create default_roles
tyrus db seed status
tyrus db seed apply
```
